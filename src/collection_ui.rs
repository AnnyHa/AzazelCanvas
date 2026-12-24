use super::*;
use azazel_canvas::adaptive::{self, Action, Frame, Library, SCENES, deployment};
#[derive(Clone, Copy)]
enum Operation {
    Activate,
    Restore,
    Switch,
}

impl Editor {
    fn allow_legacy_action(&mut self, i: usize, cx: &mut Context<Self>) -> bool {
        if self.busy {
            return false;
        }
        if LEGACY_EDITING
            && i == self.adaptive.selected
            && self.manager.artwork(i).is_ok_and(|p| p.legacy)
            && self.adaptive.matches_sources(&self.manager.sources())
        {
            return true;
        }
        self.adaptive.message = tr(
            "This selection is read-only. No changes made.",
            "Esta selección es de solo lectura. No se hicieron cambios.",
        )
        .into();
        cx.notify();
        false
    }
    pub(super) fn tr(&self, en: &'static str, es: &'static str) -> &'static str {
        tr(en, es)
    }
    pub(super) fn local_label<'a>(&self, s: &'a str) -> &'a str {
        match s {
            "Ready" => tr("Ready", "Listo"),
            "Check files" => tr("Check files", "Revisa los archivos"),
            "Empty" => tr("Empty", "Vacío"),
            "Incomplete" => tr("Incomplete", "Incompleto"),
            "Unavailable" => tr("Unavailable", "No disponible"),
            "All" => tr("All", "Todo"),
            "Menus" => tr("Menus", "Menús"),
            "Loading" => tr("Loading", "Cargas"),
            "Panels" => tr("Panels", "Paneles"),
            "Grid" => tr("Grid", "Cuadrícula"),
            "Carousel" => tr("Carousel", "Carrusel"),
            _ => s,
        }
    }
    fn change_collection(&mut self, action: Action, cx: &mut Context<Self>) {
        if !self.allow_legacy_action(self.adaptive.selected, cx) {
            return;
        }
        let Some(lib) = self.adaptive.library() else {
            return;
        };
        let i = self.adaptive.selected;
        let root = self.project_root.clone();
        let compare = !matches!(action, Action::Favorite(_));
        self.busy = true;
        self.adaptive.message = self.tr("Saving locally…", "Guardando localmente…").into();
        let task = cx
            .background_executor()
            .spawn(async move { lib.change(&root, i, action) });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |e, cx| {
                e.busy = false;
                match result {
                    Ok(lib) => {
                        if compare {
                            e.adaptive.remember();
                        }
                        e.adaptive.replace(lib);
                        e.adaptive.message = e
                            .tr(
                                "Saved locally. Installed files are unchanged.",
                                "Guardado localmente. La instalación no cambió.",
                            )
                            .into();
                    }
                    Err(err) => e.adaptive.message = err.to_string(),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn adjust_subject(&mut self, dx: i32, dy: i32, dz: i32, cx: &mut Context<Self>) {
        let Some(lib) = self.adaptive.library() else {
            return;
        };
        let old = lib.frame(SCENES[self.adaptive.selected].0);
        let next = Frame {
            x: (old.x + dx).clamp(-960, 960),
            y: (old.y + dy).clamp(-540, 540),
            scale: (old.scale as i32 + dz).clamp(25, 200) as u32,
        };
        if old != next {
            self.change_collection(Action::Adjust(next), cx);
        }
    }

    pub(super) fn profile_bar(&self, lib: &Library, cx: &mut Context<Self>) -> Div {
        let (active, total) = lib.profile();
        let mut row = studio_ui::toolbar().child(tr("Local profile", "Perfil local"));
        for n in 0..total {
            row = row.child(
                studio_ui::segment(("profile", n), format!("{}", n + 1), n == active, cx)
                    .disabled(self.busy)
                    .on_click(cx.listener(move |e, _, _, cx| {
                        if active != n {
                            e.change_collection(Action::Switch(n), cx)
                        }
                    })),
            );
        }
        row.child(
            studio_ui::secondary("copy-profile")
                .disabled(self.busy || total >= 32)
                .label(self.tr("Duplicate profile", "Duplicar perfil"))
                .on_click(cx.listener(|e, _, _, cx| e.change_collection(Action::Duplicate, cx))),
        )
    }

    pub(super) fn collection_controls(&self, lib: &Library, cx: &mut Context<Self>) -> Div {
        let i = self.adaptive.selected;
        let id = SCENES[i].0;
        let ready = lib.scenes[i].preview.is_some();
        let mut content = v_flex().gap_2();
        let compare =
            self.adaptive.comparing && self.adaptive.before.as_ref().is_some_and(|b| b.0 == i);
        let mut row = studio_ui::toolbar();
        if !self.adaptive.collections {
            row = row.child(
                studio_ui::secondary("edit-layers")
                    .disabled(self.busy)
                    .label(self.tr("Edit in Studio", "Editar en Estudio"))
                    .on_click(cx.listener(|e, _, w, cx| e.navigate(Section::Studio, w, cx))),
            );
        } else {
            for (n, (active, fav)) in lib.variants(id).into_iter().enumerate() {
                row = row.child(
                    studio_ui::segment(
                        ("pick-layer", n),
                        format!(
                            "{}{} {}",
                            if fav { "★ " } else { "" },
                            self.tr("Artwork", "Obra"),
                            n + 1
                        ),
                        active,
                        cx,
                    )
                    .disabled(self.busy || compare)
                    .on_click(cx.listener(move |e, _, _, cx| {
                        if !active {
                            e.change_collection(Action::Choose(n), cx)
                        }
                    })),
                );
                if active {
                    row = row.child(
                        studio_ui::quiet("layer-favorite")
                            .disabled(self.busy || compare)
                            .label(if fav {
                                self.tr("Unfavorite", "Quitar favorita")
                            } else {
                                self.tr("Favorite", "Marcar favorita")
                            })
                            .on_click(cx.listener(move |e, _, _, cx| {
                                e.change_collection(Action::Favorite(n), cx)
                            })),
                    );
                }
            }
            if ready && !adaptive::is_panel(id) && id != "E01" {
                let f = lib.frame(id);
                let mut tools = studio_ui::toolbar().child(format!(
                    "{} · X {}  Y {}  {}%",
                    self.tr("Drag subject", "Arrastra el personaje"),
                    f.x,
                    f.y,
                    f.scale
                ));
                for (n, (label, x, y, z)) in [
                    ("←", -10, 0, 0),
                    ("→", 10, 0, 0),
                    ("↑", 0, -10, 0),
                    ("↓", 0, 10, 0),
                    ("−", 0, 0, -5),
                    ("+", 0, 0, 5),
                ]
                .into_iter()
                .enumerate()
                {
                    let name = [
                        tr("Move left", "Mover a la izquierda"),
                        tr("Move right", "Mover a la derecha"),
                        tr("Move up", "Subir"),
                        tr("Move down", "Bajar"),
                        tr("Shrink", "Reducir"),
                        tr("Enlarge", "Ampliar"),
                    ][n];
                    tools = tools.child(
                        studio_ui::secondary(("subject", n))
                            .label(label)
                            .accessibility_label(name)
                            .w(px(studio_ui::ACTION_HEIGHT))
                            .disabled(self.busy || compare)
                            .on_click(
                                cx.listener(move |e, _, _, cx| e.adjust_subject(x, y, z, cx)),
                            ),
                    );
                }
                content = content.child(
                    tools.child(
                        studio_ui::quiet("reset-subject")
                            .label(self.tr("Reset", "Restablecer"))
                            .disabled(self.busy || compare || f == Frame::default())
                            .on_click(cx.listener(|e, _, _, cx| {
                                e.change_collection(Action::Adjust(Frame::default()), cx)
                            })),
                    ),
                );
            }
        }
        if ready && self.adaptive.before.as_ref().is_some_and(|b| b.0 == i) {
            row = row.child(
                studio_ui::segment(
                    "compare-layer",
                    if compare {
                        self.tr("Before · Show after", "Antes · Ver después")
                    } else {
                        self.tr("Show before", "Ver antes")
                    },
                    compare,
                    cx,
                )
                .disabled(self.busy)
                .on_click(cx.listener(move |e, _, _, cx| {
                    e.adaptive.comparing = !compare;
                    cx.notify();
                })),
            );
        }
        row = row.child(
            studio_ui::secondary("review-one")
                .disabled(self.busy || compare || !ready)
                .label(self.tr("Apply artwork…", "Aplicar obra…"))
                .on_click(cx.listener(move |e, _, w, cx| {
                    e.review_operation(i, Operation::Activate, w, cx)
                })),
        );
        row =
            row.child(
                studio_ui::quiet("restore-one")
                    .disabled(self.busy || compare)
                    .label(self.tr("Restore previous version…", "Restaurar versión anterior…"))
                    .on_click(cx.listener(move |e, _, w, cx| {
                        e.review_operation(i, Operation::Restore, w, cx)
                    })),
            );
        if deployment::can_switch(id) {
            row = row.child(
                studio_ui::secondary("review-switch")
                    .disabled(self.busy || compare)
                    .label(self.tr("Disable or re-enable…", "Desactivar o reactivar…"))
                    .on_click(cx.listener(move |e, _, w, cx| {
                        e.review_operation(i, Operation::Switch, w, cx)
                    })),
            );
            content.child(row)
        } else {
            content.child(row).child(studio_ui::notice(self.tr(
                "Individual disable is unavailable: the shared loading detector hides the original background before selecting a slide. Skipping this slide could leave it blank. Editing and restoring remain available.",
                "No se puede desactivar por separado: el detector de carga oculta el fondo original antes de elegir la imagen. Omitirla podría dejar la pantalla en blanco. Puedes editar y restaurar.")))
        }
    }
    pub(super) fn recovery_controls(&self, i: usize, cx: &mut Context<Self>) -> Div {
        let mut row =
            studio_ui::toolbar().child(
                studio_ui::secondary("recovery-only")
                    .label(format!(
                        "{} · {}",
                        SCENES[i].0,
                        self.tr("Restore previous version…", "Restaurar versión anterior…")
                    ))
                    .on_click(cx.listener(move |e, _, w, cx| {
                        e.review_operation(i, Operation::Restore, w, cx)
                    })),
            );
        if deployment::can_switch(SCENES[i].0) {
            row = row.child(
                studio_ui::secondary("switch-only")
                    .label(self.tr("Disable or re-enable…", "Desactivar o reactivar…"))
                    .on_click(cx.listener(move |e, _, w, cx| {
                        e.review_operation(i, Operation::Switch, w, cx)
                    })),
            );
        }
        row
    }
    fn review_operation(
        &mut self,
        i: usize,
        op: Operation,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.allow_legacy_action(i, cx) {
            return;
        }
        let lib = self.adaptive.library();
        let Some(mods) = self.manager.connected() else {
            self.adaptive.message = self
                .tr(
                    "Connect the Mods folder in Settings first.",
                    "Conecta la carpeta Mods en Ajustes.",
                )
                .into();
            cx.notify();
            return;
        };
        let root = self.project_root.clone();
        let manual = self.manager.reference.clone();
        self.busy = true;
        self.adaptive.message = self
            .tr(
                "Checking the selected destination…",
                "Comprobando el destino seleccionado…",
            )
            .into();
        let task = cx.background_executor().spawn(async move {
            let detected=library::scan(&mods).map_err(io::Error::other)?;
            if !detected.packs.iter().any(|p|p.legacy && !p.duplicate && p.destinations.get(SCENES[i].0).is_some_and(|state|
                matches!(state,library::State::Configured|library::State::Off))){
                return Err(io::Error::other(tr("This destination is incomplete or unverified. Refresh Library before continuing.", "Este destino está incompleto o sin verificar. Actualiza la Biblioteca antes de continuar.")));
            }
            let reference = match manual {
                Some(p) => p,
                None => deployment::suggest(&mods)?,
            };
            match op {
                Operation::Switch => deployment::review_switch(&root, &mods, &reference, i),
                _ => deployment::review(
                    lib.as_deref(),
                    &root,
                    &mods,
                    &reference,
                    i,
                    matches!(op, Operation::Restore),
                ),
            }
        });
        cx.notify();
        cx.spawn_in(w,async move|this,w|{
            let result=task.await;
            let _=this.update_in(w,|e,w,cx|{
                e.busy=false;
                match result {
                    Err(err)=>e.adaptive.message=format!("{} {err}",e.tr("No changes.","Sin cambios.")),
                    Ok(plan)=>{
                        e.adaptive.message.clear();
                        let plan=Arc::new(plan);
                        let title=match plan.enabling(){
                            Some(true)=>e.tr("Re-enable this replacement","Reactivar este reemplazo"),
                            Some(false)=>e.tr("Disable this replacement","Desactivar este reemplazo"),
                            None if plan.restoring()=>e.tr("Restore previous version","Restaurar versión anterior"),
                            None=>e.tr("Apply one artwork","Aplicar una obra"),
                        };
                        let (from,to,len)=plan.changes();
                        let size=if plan.enabling().is_some(){format!("{len} bytes")}else{format!("{:.1} MiB",len as f64/1048576.)};
                        let summary=format!("{} · {}\n{}\n{} → {} · {size}\n{}: {}",SCENES[i].0,SCENES[i].1,plan.destination().display().to_string().replace('\\',"\\\u{200b}"),from,to,e.tr("Local reference","Referencia local"),plan.reference().display().to_string().replace('\\',"\\\u{200b}"));
                        let text=match plan.enabling(){
                            Some(false)=>e.tr("Close the game first. This backs up one INI and skips only this artwork. The installed texture, other destinations and shared detection remain intact.","Cierra el juego primero. Se respalda un INI y se omite solo esta obra. Se conservan la textura instalada, los demás destinos y las detecciones compartidas."),
                            Some(true)=>e.tr("Close the game first. This backs up one INI and resumes drawing the installed texture, not your local draft. Other destinations keep their settings.","Cierra el juego primero. Se respalda un INI y se vuelve a dibujar la textura instalada, no el borrador local. Los demás destinos conservan sus ajustes."),
                            None=>e.tr("Close the game first. This replaces one texture after backup. Restore returns to a saved mod version, not the original game. Shared rules remain active.","Cierra el juego primero. Se respalda y reemplaza una textura. Restaurar recupera una versión del mod, no el juego original. Las reglas compartidas siguen activas.")
                        };
                        let cancel=e.tr("Cancel","Cancelar");
                        let confirm=match plan.enabling(){
                            Some(true)=>e.tr("Re-enable","Reactivar"),
                            Some(false)=>e.tr("Disable","Desactivar"),
                            None=>e.tr("Confirm replacement","Confirmar reemplazo"),
                        };
                        let entity=cx.entity();
                        w.open_dialog(cx,move|d,w,cx|{
                            let plan=plan.clone();let entity=entity.clone();
                            d.title(title).width(studio_ui::dialog_width(w)).overlay_closable(false)
                                .child(studio_ui::dialog_body(w).child(studio_ui::notice(&summary)).child(text))
                                .footer(studio_ui::dialog_actions()
                                    .child(studio_ui::secondary("cancel-one").label(cancel).on_click(|_,w,cx|w.close_dialog(cx)))
                                    .child(studio_ui::accent("commit-one",confirm,cx).on_click(move|_,w,cx|{
                                        w.close_dialog(cx);entity.update(cx,|e,cx|e.commit_one(i,plan.clone(),cx));
                                    })))
                        });
                    }
                }
                cx.notify();
            });
        }).detach();
    }
    fn commit_one(&mut self, i: usize, plan: Arc<deployment::Review>, cx: &mut Context<Self>) {
        if !self.allow_legacy_action(i, cx) {
            return;
        }
        self.busy = true;
        self.adaptive.message = self.tr("Verifying backup…", "Verificando respaldo…").into();
        let restoring = plan.restoring();
        let enabling = plan.enabling();
        let task = cx
            .background_executor()
            .spawn(async move { deployment::commit(&plan) });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |e, cx| {
                e.busy = false;
                e.adaptive.message = match result {
                    Ok(()) if enabling == Some(true) => e
                        .tr(
                            "Replacement re-enabled. The installed texture was kept.",
                            "Reemplazo reactivado. Se conservó la textura instalada.",
                        )
                        .into(),
                    Ok(()) if enabling == Some(false) => e
                        .tr(
                            "Replacement disabled. Use the same control to re-enable it.",
                            "Reemplazo desactivado. Usa el mismo control para reactivarlo.",
                        )
                        .into(),
                    Ok(()) if restoring => e
                        .tr(
                            "Previous texture restored. The mod is still enabled.",
                            "Textura anterior restaurada. El mod sigue activo.",
                        )
                        .into(),
                    Ok(()) => e
                        .tr(
                            "Texture replaced and verified. The game was not started.",
                            "Textura reemplazada y verificada. El juego no se inició.",
                        )
                        .into(),
                    Err(err) => format!(
                        "{} {err}",
                        e.tr(
                            "Could not confirm replacement.",
                            "No se pudo confirmar el reemplazo."
                        )
                    ),
                };
                cx.notify();
            });
        })
        .detach();
    }
}
