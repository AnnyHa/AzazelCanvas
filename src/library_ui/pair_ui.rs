use super::*;
use library::pair;
use pair::Mode;

impl Editor {
    pub(super) fn pair_panel(&self, cx: &mut Context<Self>) -> Div {
        let m = &self.manager;
        let blocked = self.busy
            || m.conflict
            || !m
                .inventory()
                .is_some_and(|i| i.packs.len() == 2 && i.packs.iter().all(|p| !p.duplicate));
        let mut panel=ui::panel().gap_2().child(ui::heading("Lucy + Shorekeeper · 1.0",tr("Game rules","Reglas del juego")))
            .child(div().text_sm().text_color(rgb(ui::MUTED)).child(tr(
                "Saving keeps preferences in Canvas. Standard writes fixed choices. Live adds manual keys. Neither mode sends input or reads the game.",
                "Guardar conserva tus preferencias en Canvas. Estándar fija las elecciones. Live añade teclas manuales. Ningún modo envía entradas ni lee el juego.")))
            .child(ui::notice(pair::guide()));
        let mut map = h_flex().w_full().flex_wrap().gap_2();
        for (id, key) in pair::bindings() {
            map = map.child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .rounded_md()
                    .bg(rgb(ui::GROUND))
                    .px_2()
                    .py_1()
                    .child(
                        div()
                            .font_semibold()
                            .text_color(rgb(ui::SKY))
                            .child(format!("F{key}")),
                    )
                    .child(div().text_sm().child(screen(id))),
            );
        }
        panel=panel.child(map)
            .child(div().text_sm().child(tr("Guidebook and Quests stay with Shorekeeper. P01, personal screens and loading are unchanged. Check for conflicting game shortcuts.",
                "Guidebook y Quests siguen con Shorekeeper. P01, personales y cargas no cambian. Comprueba posibles atajos del juego.")));
        if !m.pair_status.is_empty() {
            panel = panel.child(div().text_sm().child(m.pair_status.clone()));
        }
        if blocked {
            panel = panel.child(ui::notice(tr(
                "A verified pair and current preferences are required.",
                "Se necesitan el par verificado y las preferencias al día.",
            )));
        }
        panel.child(
            ui::toolbar()
                .child(
                    ui::accent("review-live", tr("Prepare Live…", "Preparar Live…"), cx)
                        .disabled(blocked)
                        .on_click(cx.listener(|e, _, w, cx| e.review_pair(Mode::Live, w, cx))),
                )
                .child(
                    ui::secondary("review-pair")
                        .label(tr("Standard · Apply…", "Estándar · Aplicar…"))
                        .disabled(blocked)
                        .on_click(cx.listener(|e, _, w, cx| e.review_pair(Mode::Standard, w, cx))),
                )
                .child(
                    ui::secondary("restore-pair")
                        .label(tr(
                            "Restore original rules…",
                            "Restaurar reglas originales…",
                        ))
                        .disabled(blocked)
                        .on_click(cx.listener(|e, _, w, cx| e.review_pair(Mode::Restore, w, cx))),
                ),
        )
    }

    fn review_pair(&mut self, mode: Mode, w: &mut Window, cx: &mut Context<Self>) {
        let restore = mode == Mode::Restore;
        if self.busy || self.manager.conflict || self.manager.section != Section::Library {
            return;
        }
        let m = &mut self.manager;
        m.generation += 1;
        m.checking = false;
        self.busy = true;
        m.message = tr(
            "Checking the pair and its textures. No files changed.",
            "Verificando el par y sus texturas. No se han cambiado archivos.",
        )
        .into();
        let prefs = m.draft.clone();
        let saved = m.saved.clone();
        let data = m.data.clone();
        let session = m.session;
        let task = cx.background_executor().spawn(async move {
            let plan = pair::review(&data, &prefs, session, mode);
            (plan, prefs)
        });
        cx.notify();
        cx.spawn_in(w,async move|weak,w|{
            let (result,prefs)=task.await;
            let _=weak.update_in(w,|e,w,cx|{
                e.busy=false;
                let plan=match result {
                    Ok(value) if value.saved==saved=>Arc::new(value),
                    Ok(_)=>{
                        e.manager.conflict=true;
                        e.manager.message=tr("Preferences changed. Reload before reviewing.","Las preferencias cambiaron. Recárgalas antes de revisar.").into();
                        cx.notify();return;
                    }
                    Err(err)=>{
                        e.manager.message=azazel_canvas::ui_format!("Review stopped: {err}","Revisión detenida: {err}");
                        cx.notify();return;
                    }
                };
                e.manager.message.clear();
                let title=if mode==Mode::Live {tr("Prepare manual Live keys?","¿Preparar las teclas manuales de Live?")}else if restore {tr("Restore WWMI session rules?","¿Restaurar el reparto de WWMI?")}
                    else {tr("Apply these seven assignments?","¿Aplicar estas siete asignaciones?")};
                let confirm=if mode==Mode::Live {tr("Write Live rules","Escribir reglas Live")}else if restore {tr("Restore rules","Restaurar reglas")}else{tr("Apply to game","Aplicar al juego")};
                let entity=cx.entity();
                let cancel=cx.focus_handle();
                let first=std::cell::Cell::new(true);
                w.open_dialog(cx,move|d,w,cx|{
                    if first.replace(false){cancel.focus(w,cx);}
                    let plan=plan.clone();
                    let prefs=prefs.clone();
                    let saved=saved.clone();
                    let entity=entity.clone();
                    let body=ui::dialog_body(w)
                        .child(ui::notice(tr(
                            "Only the listed INI files will change. Do not reload while writing. Wait for verification, then press F10 yourself. This does not save your Canvas preferences.",
                            "Solo se cambiarán los INI indicados. No recargues durante la escritura. Espera la verificación y pulsa F10 manualmente. Esto no guarda las preferencias de Canvas."
                        )))
                        .child(div().text_sm().child(plan.summary.replace('\\',"\\\u{200b}")));
                    d.title(title).width(ui::dialog_width(w)).overlay_closable(false)
                        .child(body).footer(ui::dialog_actions()
                            .child(ui::secondary("cancel-pair").track_focus(&cancel).label(tr("Cancel","Cancelar"))
                                .on_click(|_,w,cx|w.close_dialog(cx)))
                            .child(ui::accent("confirm-pair",confirm,cx).on_click(move|_,w,cx|{
                                w.close_dialog(cx);
                                entity.update(cx,|e,cx|{
                                    if e.busy || e.manager.conflict || e.manager.section!=Section::Library || e.manager.draft!=prefs || e.manager.saved!=saved {
                                        e.manager.message=tr("Selection changed. Review again.","La selección cambió. Revisa de nuevo.").into();
                                        cx.notify();return;
                                    }
                                    e.commit_pair(plan.clone(),cx);
                                });
                            })))
                });
                cx.notify();
            });
        }).detach();
    }

    fn commit_pair(&mut self, plan: Arc<pair::Review>, cx: &mut Context<Self>) {
        self.busy = true;
        let m = &mut self.manager;
        m.generation += 1;
        m.checking = false;
        m.message = tr(
            "Backing up and verifying the rules. Do not press F10.",
            "Respaldando y verificando las reglas. No pulses F10.",
        )
        .into();
        let prefs = m.draft.clone();
        let data = m.data.clone();
        let session = m.session;
        let mode = plan.mode;
        let task = cx
            .background_executor()
            .spawn(async move { pair::commit(&data, &prefs, session, &plan) });
        cx.notify();
        cx.spawn(async move|weak,cx|{
            let result=task.await;
            let _=weak.update(cx,|e,cx|{
                e.busy=false;
                e.manager.message=match result {
                    Ok(()) if mode==Mode::Live=>tr("Live rules verified on disk. Press F10 once, then use the shortcuts. Game state unknown.","Reglas Live verificadas en disco. Pulsa F10 una vez y usa los atajos. Estado del juego desconocido.").into(),
                    Ok(()) if mode==Mode::Restore=>tr("Original rules restored and verified. Press F10 manually. In-game result unverified.","Reglas originales restauradas y verificadas. Pulsa F10 manualmente. Resultado en el juego sin verificar.").into(),
                    Ok(())=>tr("Rules written and verified. Press F10 manually. In-game result unverified.","Reglas escritas y verificadas. Pulsa F10 manualmente. Resultado en el juego sin verificar.").into(),
                    Err(err)=>azazel_canvas::ui_format!("Do not reload. Operation stopped: {err}","No recargues. Operación detenida: {err}"),
                };
                if let Some(path)=e.manager.connected(){e.scan(path,false,cx);}
                cx.notify();
            });
        }).detach();
    }
}
