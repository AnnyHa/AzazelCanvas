use super::*;
use azazel_canvas::installed::{self, Inventory, Preference};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Route {
    Studio,
    Connect,
    Settings,
    Packs,
}
pub(super) struct Mods {
    pub(super) return_to_editor: bool,
    all_versions: bool,
    settings: PathBuf,
    pub(super) pref: Preference,
    suggested: Option<PathBuf>,
    pub(super) route: Route,
    inventory: Option<Result<Inventory, String>>,
    pub(super) message: String,
}
impl Mods {
    pub fn new(settings: PathBuf, candidate: Option<PathBuf>, welcome: bool) -> io::Result<Self> {
        let pref = installed::load(&settings)?;
        Ok(Self {
            return_to_editor: false,
            all_versions: false,
            route: if welcome && pref.is_none() {
                Route::Connect
            } else {
                Route::Studio
            },
            suggested: if pref.as_ref().is_none_or(|p| p.folder.is_none()) {
                installed::suggestion(candidate)
            } else {
                None
            },
            settings,
            pref: pref.unwrap_or_default(),
            inventory: None,
            message: String::new(),
        })
    }
    pub fn follow(cx: &mut Context<Editor>) {
        cx.spawn(async move |weak, cx| {
            loop {
                let Ok(path) = weak.update(cx, |e, _| e.mods.pref.folder.clone()) else {
                    break;
                };
                if let Some(path) = path {
                    let scan = path.clone();
                    let inventory = cx
                        .background_executor()
                        .spawn(async move { installed::scan(&scan).map_err(|e| e.to_string()) })
                        .await;
                    if weak
                        .update(cx, |e, cx| {
                            if e.mods.pref.folder.as_ref() == Some(&path)
                                && e.mods.inventory.as_ref() != Some(&inventory)
                            {
                                e.mods.inventory = Some(inventory);
                                cx.notify();
                            }
                        })
                        .is_err()
                    {
                        break;
                    }
                }
                cx.background_executor().timer(Duration::from_secs(2)).await;
            }
        })
        .detach();
    }
    fn status(&self, es: bool) -> String {
        if self.pref.folder.is_none() {
            return if es { "Sin conexión" } else { "Not connected" }.into();
        }
        match &self.inventory {
            None => if es {
                "Revisando carpeta…"
            } else {
                "Checking folder…"
            }
            .into(),
            Some(Err(_)) => if es {
                "Carpeta no disponible"
            } else {
                "Folder unavailable"
            }
            .into(),
            Some(Ok(i)) => {
                let packs = i.packs.len() + usize::from(i.podcast);
                if es {
                    format!(
                        "{packs} paquetes · {} texturas · {} sin leer",
                        i.adaptive.len(),
                        i.unreadable
                    )
                } else {
                    format!(
                        "{packs} packs · {} textures · {} unreadable",
                        i.adaptive.len(),
                        i.unreadable
                    )
                }
            }
        }
    }
}
impl Editor {
    pub(super) fn available_collection(&self, s: azazel_canvas::atlas::Surface) -> bool {
        self.mods
            .inventory
            .as_ref()
            .and_then(|i| i.as_ref().ok())
            .is_some_and(|inv| {
                inv.packs.iter().any(|p| {
                    p.collection
                        .as_ref()
                        .ok()
                        .and_then(Option::as_ref)
                        .is_some_and(|c| c.groups.iter().any(|g| g.surface() == Some(s)))
                })
            })
    }
    pub(super) fn show_collections(&mut self, cx: &mut Context<Self>) {
        self.mods.all_versions = true;
        self.mods.return_to_editor = true;
        self.mods_go(Route::Packs, cx)
    }
    fn import_collection(
        &mut self,
        path: PathBuf,
        catalog: azazel_canvas::collection::Catalog,
        s: azazel_canvas::atlas::Surface,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        self.busy = true;
        let root = self.project_root.clone();
        let initialize = self.may_initialize_collection(s);
        let task = cx.background_executor().spawn(async move {
            azazel_canvas::collection::import_group(&root, &path, s, &catalog, initialize)
        });
        cx.notify();
        cx.spawn(async move|this,cx|{let result=task.await;let _=this.update(cx,|e,cx|{e.busy=false;match result{
            Ok(v)=>{e.refresh_collection(s,v,initialize);e.mods.message=azazel_canvas::ui_format!("{} variants available in the studio. Existing choices and drafts were kept.", "{}: variantes disponibles en el estudio. Se conservaron las selecciones y borradores.",s.name());},
            Err(err)=>e.mods.message=azazel_canvas::ui_format!("Collection import failed: {err}", "No se pudo importar la colección: {err}")
        }cx.notify();});}).detach();
    }
    pub(super) fn mods_go(&mut self, route: Route, cx: &mut Context<Self>) {
        if route != Route::Packs {
            self.mods.return_to_editor = false;
        }
        self.mods.route = route;
        self.mods.message.clear();
        cx.notify();
    }
    fn mods_write(
        &mut self,
        folder: Option<PathBuf>,
        inventory: Option<Inventory>,
        route: Route,
        cx: &mut Context<Self>,
    ) {
        let pref = Preference { folder };
        match installed::store(&self.mods.settings, &pref) {
            Ok(()) => {
                self.mods.pref = pref;
                self.mods.inventory = inventory.map(Ok);
                self.mods_go(route, cx);
            }
            Err(e) => {
                self.mods.message = azazel_canvas::ui_format!(
                    "Settings were not changed: {e}",
                    "Los ajustes no cambiaron: {e}"
                )
            }
        }
        cx.notify();
    }
    fn mods_connect(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.busy = true;
        let scan = path.clone();
        let app = self.app_data.join("AzazelCanvas");
        let task = cx.background_executor().spawn(async move {
            let inventory = installed::scan(&scan)?;
            let canonical = scan.canonicalize()?;
            let data = match app.canonicalize() {
                Ok(p) => p,
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    app.parent().unwrap().canonicalize()?.join("AzazelCanvas")
                }
                Err(e) => return Err(e),
            };
            if canonical.starts_with(&data) || data.starts_with(&canonical) {
                return Err(io::Error::other(azazel_canvas::i18n::text(
                    "Choose a folder separate from Azazel Canvas data",
                    "Elige una carpeta fuera de los datos de Azazel Canvas",
                )));
            }
            Ok(inventory)
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |e, cx| {
                e.busy = false;
                match r {
                    Ok(i) => e.mods_write(Some(path), Some(i), Route::Packs, cx),
                    Err(err) => {
                        e.mods.message = azazel_canvas::ui_format!(
                            "Could not connect: {err}",
                            "No se pudo conectar: {err}"
                        )
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn mods_choose(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.busy = true;
        let picker = cx.prompt_for_paths(PathPromptOptions {
            directories: true,
            files: false,
            multiple: false,
            prompt: Some(
                azazel_canvas::i18n::text("Connect Mods folder", "Conectar carpeta Mods").into(),
            ),
        });
        cx.notify();
        cx.spawn_in(w, async move |this, w| {
            let r = picker
                .await
                .map_err(io::Error::other)
                .and_then(|v| v.map_err(io::Error::other));
            let _ = this.update_in(w, |e, _, cx| {
                e.busy = false;
                match r {
                    Ok(Some(files)) => {
                        if let Some(path) = files.into_iter().next() {
                            e.mods_connect(path, cx)
                        }
                    }
                    Ok(None) => {}
                    Err(err) => {
                        e.mods.message = azazel_canvas::ui_format!(
                            "Folder picker failed: {err}",
                            "Error al seleccionar carpeta: {err}"
                        )
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub fn mods_screen(&self, cx: &mut Context<Self>) -> AnyElement {
        let m = &self.mods;
        let first = m.route == Route::Connect;
        let list = m.route == Route::Packs;
        let mut layout = studio_ui::page().id("mods-workspace");
        if list && m.return_to_editor {
            layout = layout.child(
                h_flex().flex_wrap().gap_2().child(
                    studio_ui::quiet("mods-home")
                        .label(self.tr("‹ Back to editor", "‹ Volver al editor"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|e, _, _, cx| e.mods_go(Route::Studio, cx))),
                ),
            )
        }
        if !list {
            layout = layout.child(self.preferences_bar(cx));
        }
        layout = layout.child(studio_ui::title(if first {
            self.tr("Connect Mods folder", "Conectar carpeta Mods")
        } else if list {
            self.tr("Installed packs", "Paquetes instalados")
        } else {
            self.tr("Mods folder", "Carpeta Mods")
        }));
        if list {
            layout=layout.child(div().child(self.tr("The inventory updates automatically. Review verifies the selected texture and its rules before any replacement.","El inventario se actualiza automáticamente. La revisión comprueba la textura y sus reglas antes de reemplazarla.")));
        } else {
            layout=layout.child(div().child(self.tr("Connecting a folder only reads its inventory. Activation and restore each require confirmation.","Conectar una carpeta solo lee su inventario. Activar y restaurar requieren confirmación independiente.")));
        }
        if let Some(root) = &m.pref.folder {
            layout = layout.child(studio_ui::notice(&format!(
                "{}\n{}",
                m.status(self.preferences.spanish),
                root.to_string_lossy().replace('\\', "\\\u{200b}")
            )))
        }
        if let Some(Err(err)) = &m.inventory {
            layout = layout.child(div().child(azazel_canvas::ui_format!(
                "Cannot read this location: {err}. The connection is kept.",
                "No se puede leer esta ubicación: {err}. Se conserva la conexión."
            )))
        }
        if list {
            if m.pref.folder.is_none() {
                layout = layout.child(studio_ui::notice(self.tr(
                    "No Mods folder connected.",
                    "No hay una carpeta Mods conectada.",
                )))
            }
            if let Some(Ok(inv)) = &m.inventory {
                if !inv.adaptive.is_empty() {
                    let mut destinations = studio_ui::toolbar();
                    for &i in &inv.adaptive {
                        let (id, name) = azazel_canvas::adaptive::SCENES[i];
                        destinations = destinations.child(
                            studio_ui::secondary(("installed-layer", i))
                                .label(format!("{id} · {}", self.local_label(name)))
                                .disabled(self.busy)
                                .on_click(cx.listener(move |e, _, w, cx| {
                                    e.mods_go(Route::Studio, cx);
                                    e.adaptive.select_destination(i);
                                    e.adaptive.collections = true;
                                    e.echo_focus.focus(w, cx);
                                    e.load_adaptive(None, cx);
                                })),
                        );
                    }
                    layout = layout
                        .child(studio_ui::title(format!(
                            "{} · {} / 21",
                            self.tr("Open in Collections", "Abrir en Colecciones"),
                            inv.adaptive.len()
                        )))
                        .child(destinations);
                }
                if inv.podcast {
                    layout = layout.child(
                        studio_ui::panel()
                            .child(studio_ui::heading(azazel_canvas::i18n::text("Pioneer Podcast / Podcast Tasks", "Pioneer Podcast / Tareas del podcast"), "Azazel-Podcast-P31"))
                            .child(self.tr("P31.dds · Editing the local draft leaves the installed file unchanged.","P31.dds · Editar el borrador local no cambia la instalación."))
                            .child(h_flex().child(
                                studio_ui::secondary("edit-podcast")
                                    .label(self.tr("Edit Podcast Tasks","Editar tareas del podcast"))
                                    .disabled(self.busy)
                                    .on_click(cx.listener(|e, _, _, cx| {
                                        e.mods_go(Route::Studio, cx);
                                        e.studio_home(cx);
                                        e.atlas_select(azazel_canvas::atlas::Surface::Podcast, cx);
                                    })),
                            )),
                    );
                } else if inv.packs.is_empty() && inv.adaptive.is_empty() && inv.unreadable == 0 {
                    layout = layout.child(studio_ui::notice(self.tr(
                        "No recognized packs or screens found.",
                        "No se encontraron paquetes ni pantallas compatibles.",
                    )))
                }
                let newest = inv.packs.first().and_then(|p| p.version);
                let latest = inv.packs.iter().filter(|p| p.version == newest).count();
                if inv.packs.len() > 1 {
                    layout=layout.child(studio_ui::notice(if latest>1{azazel_canvas::i18n::text("Multiple installations share the latest or unknown version. No folder is preferred. The loader can still use every installed copy.", "Varias instalaciones tienen la misma versión o una versión desconocida. No hay una carpeta preferida. El cargador puede usar todas las copias.")}else{azazel_canvas::i18n::text("Older copies are also installed. Hiding them here does not disable their loader rules.", "También hay copias anteriores. Ocultarlas aquí no desactiva sus reglas.")}));
                    if latest < inv.packs.len() {
                        layout = layout.child(
                            h_flex().child(
                                Button::new("other-versions")
                                    .ghost()
                                    .label(if m.all_versions {
                                        azazel_canvas::i18n::text(
                                            "Show latest only",
                                            "Mostrar solo la última",
                                        )
                                    } else {
                                        azazel_canvas::i18n::text(
                                            "Show older installations",
                                            "Ver instalaciones anteriores",
                                        )
                                    })
                                    .on_click(cx.listener(|e, _, _, cx| {
                                        e.mods.all_versions = !e.mods.all_versions;
                                        cx.notify()
                                    })),
                            ),
                        );
                    }
                }
                for (idx, p) in inv
                    .packs
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| m.all_versions || p.version == newest)
                {
                    let name = p
                        .folder
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    layout = layout.child(
                        studio_ui::panel()
                            .id(("installed-pack", idx))
                            .role(gpui::accesskit::Role::Group)
                            .aria_label(format!(
                                "Shorekeeper, {name}, {}",
                                p.destinations.iter().map(|s|self.local_label(s)).collect::<Vec<_>>().join(", ")
                            ))
                            .child(studio_ui::heading(
                                &format!(
                                    "Shorekeeper · {}",
                                    p.version
                                        .map(|v| v.to_string())
                                        .unwrap_or_else(|| azazel_canvas::i18n::text("Version unknown", "Versión desconocida").into())
                                ),
                                name,
                            ))
                            .child(if p.destinations.is_empty() {
                                azazel_canvas::i18n::text("No known destination files present", "No hay archivos de destino reconocidos").into()
                            } else {
                                p.destinations.iter().map(|s|self.local_label(s)).collect::<Vec<_>>().join(" · ")
                            })
                            .when_some(p.collection.as_ref().err(), |d, err| {
                                d.child(studio_ui::notice(&azazel_canvas::ui_format!("Collection unavailable: {err}", "Colección no disponible: {err}"
                                )))
                            })
                            .when_some(
                                p.collection.as_ref().ok().and_then(Option::as_ref),
                                |mut d, c| {
                                    for (i, g) in c.groups.iter().enumerate() {
                                        if let Some(s) = g.surface() {
                                            let cat = c.clone();
                                            let path = p.folder.clone();
                                            d = d.child(
                                                h_flex()
                                                    .flex_wrap()
                                                    .gap_2()
                                                    .items_center()
                                                    .child(div().child(azazel_canvas::ui_format!("{} · {} variants · Author favorite: {}", "{} · {} variantes · Favorita del autor: {}",
                                                        self.local_label(s.name()),
                                                        g.variants.len(),
                                                        g.favorite_title()
                                                    )))
                                                    .child(
                                                        Button::new((
                                                            "import-pack-variants",
                                                            idx * 6 + i,
                                                        ))
                                                        .outline()
                                                        .h(px(studio_ui::ACTION_HEIGHT))
                                                        .label(azazel_canvas::ui_format!("Import {} variants", "Importar variantes de {}",
                                                            self.local_label(s.name())
                                                        ))
                                                        .disabled(self.busy)
                                                        .on_click(cx.listener(
                                                            move |e, _, _, cx| {
                                                                e.import_collection(
                                                                    path.clone(),
                                                                    cat.clone(),
                                                                    s,
                                                                    cx,
                                                                )
                                                            },
                                                        )),
                                                    ),
                                            );
                                        }
                                    }
                                    d
                                },
                            ),
                    );
                }
            }
        } else {
            if m.pref.folder.is_none()
                && let Some(s) = m.suggested.clone()
            {
                layout = layout
                    .child(studio_ui::notice(&azazel_canvas::ui_format!(
                        "Suggested location: {}",
                        "Ubicación sugerida: {}",
                        s.to_string_lossy().replace('\\', "\\\u{200b}")
                    )))
                    .child(
                        studio_ui::secondary("mods-suggested")
                            .label(self.tr("Use suggested folder", "Usar carpeta sugerida"))
                            .disabled(self.busy)
                            .on_click(
                                cx.listener(move |e, _, _, cx| e.mods_connect(s.clone(), cx)),
                            ),
                    );
            }
            let mut actions = h_flex().flex_wrap().gap_2().child(
                studio_ui::accent(
                    "choose-mods",
                    if m.pref.folder.is_some() {
                        self.tr("Change folder…", "Cambiar carpeta…")
                    } else {
                        self.tr("Choose folder…", "Elegir carpeta…")
                    },
                    cx,
                )
                .disabled(self.busy)
                .on_click(cx.listener(|e, _, w, cx| e.mods_choose(w, cx))),
            );
            if first || m.pref.folder.is_some() {
                actions = actions.child(
                    studio_ui::quiet("mods-skip")
                        .label(if first {
                            self.tr("Not now", "Ahora no")
                        } else {
                            self.tr("Disconnect", "Desconectar")
                        })
                        .disabled(self.busy)
                        .on_click(cx.listener(move |e, _, _, cx| {
                            e.mods_write(
                                None,
                                None,
                                if first {
                                    Route::Studio
                                } else {
                                    Route::Settings
                                },
                                cx,
                            )
                        })),
                );
            }
            layout = layout.child(actions);
        }
        if !m.message.is_empty() {
            layout = layout.child(studio_ui::notice(&m.message))
        }
        layout.into_any_element()
    }
}
