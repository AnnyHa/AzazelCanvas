use super::*;
use candidate::{
    installed::{Catalog, Connection, Selection},
    session::{Key, SCENES},
};
use library::Preferences;
#[cfg(feature = "connected")]
use {candidate::installed::{Operation, Plan}, library::pair};
use std::{path::Path, sync::Mutex};

#[cfg(not(any(feature = "connected", feature = "preview", feature = "authoring")))]
fn controls(profile: library::interactive::Profile) -> candidate::core_ui::Core {
    candidate::core_ui::Core {
        saved: profile.settings(),
        draft: profile.settings(),
        previous: profile.previous(),
        commit: Arc::new(move |next| profile.commit(next).map(controls)),
    }
}

pub fn run(root: PathBuf, data: PathBuf, compact: bool, spanish: bool) -> io::Result<()> {
    let title = if cfg!(feature = "connected") {
        "Azazel Canvas · Live 5.3.16"
    } else {
        "Azazel Canvas"
    };
    let preferences = if cfg!(feature = "connected") {
        None
    } else {
        Some(candidate::Preferences::load(
            library::preview_preferences::load_viewer()?,
            library::preview_preferences::save_viewer,
        )?)
    };
    let access = Arc::new(Mutex::new(()));
    let connection = Connection {
        folder: root.display().to_string(),
        set_language: i18n::set_spanish,
        scan: Arc::new(move || scan(&root, &data, access.clone())),
    };
    i18n::set_spanish(spanish);
    candidate::run(
        if compact { 572 } else { 1122 },
        spanish,
        title,
        candidate::Host {
            connection: Some(connection),
            preferences,
            poll: (!cfg!(feature = "connected")).then_some(pad::candidate_frames),
            ..Default::default()
        },
    )
}

fn draft(saved: &Option<Preferences>, root: &Path, ids: &[String], selection: Selection) -> Preferences {
    let mut prefs = saved.clone().unwrap_or_default();
    prefs.folder = Some(root.to_owned());
    prefs.priority = selection.priority;
    prefs.order.retain(|id| !ids.contains(id));
    for owner in selection.order {
        prefs.order.push(ids[owner].clone());
        if selection.hidden[owner] {
            prefs.hidden.insert(ids[owner].clone());
        } else {
            prefs.hidden.remove(&ids[owner]);
        }
    }
    #[cfg(feature = "connected")]
    for (i, menu) in pair::MENUS.into_iter().enumerate() {
        if let Some(owner) = selection.pins[i] {
            prefs.overrides.insert(menu.into(), ids[owner].clone());
        } else {
            prefs.overrides.remove(menu);
        }
    }
    prefs
}

fn scan(root: &Path, data: &Path, access: Arc<Mutex<()>>) -> io::Result<Catalog> {
    if root.starts_with(data) || data.starts_with(root) {
        return Err(io::Error::other(tr(
            "Choose a folder separate from Canvas data.",
            "La carpeta debe estar separada de los datos de Canvas.",
        )));
    }
    let saved = library::load(data)?;
    if let Some(folder) = saved.as_ref().and_then(|p| p.folder.as_ref())
        && folder != root
    {
        return Err(io::Error::other(tr(
            "Saved connection differs from this shortcut. Check the folder before continuing.",
            "La conexión guardada no coincide con el acceso. Revisa la carpeta antes de continuar.",
        )));
    }
    #[cfg(feature = "connected")]
    let inv = pair::scan_cards(root, None).map_err(io::Error::other)?;
    #[cfg(not(feature = "connected"))]
    let inv = library::scan_cards(root, None).map_err(io::Error::other)?;
    let ids: Vec<String> = if inv.core.is_some() {
        inv.packs.iter().map(|p| p.id.clone()).collect()
    } else {
        candidate::session::IDS.map(String::from).into()
    };
    let disk_routes = if let Some(core) = &inv.core {
        let unsupported = || {
            io::Error::other(tr(
                "Unsupported Core assignment. Check the installed collections.",
                "Asignación de Core incompatible. Revisa las colecciones instaladas.",
            ))
        };
        let route = |id: &str, key: &str| -> io::Result<Key> {
            Ok(Key {
                owner: ids.iter().position(|v| v == id).ok_or_else(unsupported)?,
                scene: SCENES
                    .iter()
                    .position(|s| s.0 == key)
                    .ok_or_else(unsupported)?,
            })
        };
        Some(
            core.owners
                .iter()
                .map(|(key, id)| route(id, key))
                .chain(core.loading.iter().map(|s| route(&s.pack, &s.slide)))
                .collect::<io::Result<Vec<_>>>()?,
        )
    } else {
        #[cfg(not(feature = "connected"))]
        return Err(io::Error::other(tr(
            "Azazel Core is missing. Check the Mods folder and refresh.",
            "Falta Azazel Core. Revisa la carpeta Mods y actualiza.",
        )));
        #[cfg(feature = "connected")]
        None
    };
    let mut prefs = saved.clone().unwrap_or_default();
    prefs.reconcile(&inv);
    let mut order: Vec<_> = (0..ids.len()).collect();
    order.sort_by_key(|&owner| {
        prefs
            .order
            .iter()
            .position(|id| id == &ids[owner])
            .unwrap_or(usize::MAX)
    });
    let selection = Selection {
        order,
        priority: prefs.priority,
        hidden: ids.iter().map(|id| prefs.hidden.contains(id)).collect(),
        #[cfg(not(feature = "connected"))]
        pins: [None; candidate::session::GLOBALS],
        #[cfg(feature = "connected")]
        pins: std::array::from_fn(|i| {
            if disk_routes.is_some() || i >= pair::MENUS.len() {
                return None;
            }
            prefs
                .overrides
                .get(SCENES[i].0)
                .and_then(|id| ids.iter().position(|v| id == v))
        }),
    };
    let mut available = vec![[false; SCENES.len()]; ids.len()];
    let mut covers = vec![None; ids.len()];
    let mut versions = vec![String::new(); ids.len()];
    let mut names = ids.clone();
    let mut messages = inv.issues.clone();
    #[cfg(not(any(feature = "connected", feature = "preview", feature = "authoring")))]
    let interactive = match library::interactive::Profile::open(root, data, &inv, &saved) {
        Ok(profile) => profile.map(controls),
        Err(error) => {
            messages.push(format!("Canvas.ini · {}: {error}", tr("Read-only", "Solo lectura")));
            None
        }
    };
    #[cfg(any(feature = "connected", feature = "preview", feature = "authoring"))]
    let interactive = None;
    for (owner, id) in ids.iter().enumerate() {
        let Some(pack) = inv.packs.iter().find(|p| p.id == *id && !p.duplicate) else {
            continue;
        };
        names[owner] = pack.character.clone();
        versions[owner] = pack.version.clone();
        covers[owner] = pack.cover.as_ref().map(|c| c.thumbnail().to_vec());
        for (scene, (code, _)) in SCENES.iter().enumerate() {
            available[owner][scene] = pack.available(code);
            #[cfg(feature = "connected")]
            if disk_routes.is_none() && owner == 0 && *code == "GB" && !available[owner][scene] {
                match pair::lucy_guide_preview(pack) {
                    Ok(available_preview) => available[owner][scene] = available_preview,
                    Err(err) => messages.push(format!("Lucy · Guidebook: {err}")),
                }
            }
        }
    }
    #[cfg(feature = "connected")]
    let revision = if disk_routes.is_none() {
        match pair::connection_status(root) {
            Ok((label, profile)) => {
                messages.push(label);
                Some(profile)
            }
            Err(err) => {
                messages.push(err.to_string());
                None
            }
        }
    } else {
        None
    };
    #[cfg(not(feature = "connected"))]
    let direct_sizes = [None; SCENES.len()];
    #[cfg(feature = "connected")]
    let direct_sizes = SCENES.map(|(key, _)| revision.and_then(|profile| profile.dimensions(key)));
    #[cfg(feature = "connected")]
    if revision.is_none() && disk_routes.is_none() {
        for (i, (key, _)) in SCENES.iter().enumerate() {
            if pair::Profile::Echo.dimensions(key).is_some() || pair::PANELS.contains(key) {
                for pack in &mut available {
                    pack[i] = false;
                }
            }
        }
    }
    #[cfg(feature = "connected")]
    let valid = disk_routes.is_none() && revision.is_some()
        && (direct_sizes[7].is_none() || available[1][7])
        && (!matches!(
            revision,
            Some(
                pair::Profile::Forte
                    | pair::Profile::Echo
                    | pair::Profile::Panels
                    | pair::Profile::Combined
            )
        ) || (available[1][8] && inv.packs.iter().all(|pack| pack.available("FOR"))))
        && (revision != Some(pair::Profile::Echo)
            || inv.packs.iter().all(|pack| pack.available("E3")))
        && (!revision.is_some_and(pair::Profile::has_panels)
            || inv
                .packs
                .iter()
                .all(|pack| pair::PANELS.iter().all(|key| pack.available(key))))
        && versions.iter().all(|v| v == "1.0")
        && inv.packs.len() == 2
        && inv
            .packs
            .iter()
            .all(|pack| pair::MENUS.iter().all(|code| pack.assignable(code)));
    let data = data.to_owned();
    let root = root.to_owned();
    let folder = root.clone();
    let store = data.clone();
    let expected = saved.clone();
    let save_ids = ids.clone();
    let core_mode = disk_routes.is_some();
    let save = Arc::new(move |selection| {
        let mut next = draft(&expected, &folder, &save_ids, selection);
        if core_mode {
            next.overrides = expected.as_ref().map(|p| p.overrides.clone()).unwrap_or_default();
        }
        library::save(&store, &expected, &next)
    });
    #[cfg(feature = "connected")]
    let write_access = access.clone();
    #[cfg(feature = "connected")]
    let preview_root = root.clone();
    #[cfg(feature = "connected")]
    let review_ids = ids.clone();
    #[cfg(feature = "connected")]
    let review = Arc::new(move |selection: Selection, session, op, spanish| {
        i18n::set_spanish(spanish);
        let prefs = draft(&saved, &root, &review_ids, selection);
        let mode = match op {
            Operation::Standard => pair::Mode::Standard,
            Operation::Live => pair::Mode::Live,
            Operation::Restore => pair::Mode::Restore,
        };
        let plan = pair::review(&data, &prefs, session, mode)?;
        if Some(plan.revision()) != revision {
            return Err(io::Error::other(tr(
                "Menu rules changed. Refresh Library.",
                "Cambiaron las reglas de los menús. Actualiza la Biblioteca.",
            )));
        }
        if plan.saved != saved {
            return Err(io::Error::other(tr(
                "Preferences changed. Refresh Library.",
                "Las preferencias cambiaron. Actualiza la Biblioteca.",
            )));
        }
        let backup = data.clone();
        let summary = plan.summary.clone();
        let changed = plan.changed_count();
        let gate = write_access.clone();
        let commit = Box::new(move || {
            let _guard = gate
                .lock()
                .map_err(|_| io::Error::other("Preview lock unavailable"))?;
            pair::commit(&backup, &prefs, session, &plan)
        });
        Ok(Plan {
            summary,
            changed,
            commit,
        })
    });
    Ok(Catalog {
        interactive,
        ids: ids.clone(),
        names,
        disk_routes,
        #[cfg(feature = "connected")]
        panel_route: revision.is_some_and(pair::Profile::has_panels),
        #[cfg(not(feature = "connected"))]
        panel_route: false,
        direct_sizes,
        selection,
        available,
        covers,
        versions,
        #[cfg(feature = "connected")]
        valid,
        status: messages.join("\n"),
        #[cfg(feature = "connected")]
        keys: pair::bindings().collect(),
        save,
        #[cfg(feature = "connected")]
        review,
        load: Arc::new(move |owner, scene| {
            // A DDS load revalidates its INI. Do not hold that file open during a replacement.
            let _guard = access
                .lock()
                .map_err(|_| io::Error::other("Preview lock unavailable"))?;
            let pack = inv
                .packs
                .iter()
                .find(|p| p.id == ids[owner] && !p.duplicate)
                .ok_or_else(|| {
                    io::Error::other(tr("Collection unavailable", "Colección no disponible"))
                })?;
            #[cfg(feature = "connected")]
            if let Some(profile) = revision
                && direct_sizes[scene].is_some()
            {
                return Ok((
                    pair::direct_preview(&preview_root, owner, SCENES[scene].0, profile)?,
                    None,
                    None,
                ));
            }
            pack.preview_layers(SCENES[scene].0)
        }),
    })
}
