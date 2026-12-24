#![cfg(windows)]

use azazel_canvas::library::{self, Preferences, Problem, State};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn root(dir: &Path) -> PathBuf {
    let wwmi = dir.join("WWMI");
    let core = wwmi.join("Core").join("WWMI");
    fs::create_dir_all(&core).unwrap();
    fs::write(core.join("WuWa-Model-Importer.ini"), "namespace=WWMIv1\n").unwrap();
    fs::write(
        wwmi.join("d3dx.ini"),
        "[Include]\r\ninclude_recursive = Mods\r\n",
    )
    .unwrap();
    let mods = wwmi.join("Mods");
    fs::create_dir(&mods).unwrap();
    mods
}
fn fixture(root: &Path, name: &str, id: &str) -> PathBuf {
    let pack = root.join(format!("Azazel-{name}"));
    fs::create_dir(&pack).unwrap();
    let spec = serde_json::json!({"schema":1,"id":format!("azazel.{id}"),"name":name,
        "character":name,"version":"1.0","destinations":{"ST01":true,"FOR":true,"GB":true,"H06":true,"H06B":false}});
    fs::write(pack.join("azazel.collection.json"), spec.to_string()).unwrap();
    let mut rules = format!("namespace = Azazel_{id}\n");
    for key in ["ST01", "FOR", "GB", "Nav", "Daily", "Weekly", "H06", "H06B"] {
        rules += &format!("[Resource{key}]\nfilename = {key}.dds\n");
        fs::write(pack.join(format!("{key}.dds")), [0u8; 148]).unwrap();
    }
    fs::write(pack.join("Azazel.ini"), rules).unwrap();
    pack
}
#[test]
fn language_is_separate_from_drafts_and_rejects_external_changes() {
    use azazel_canvas::i18n::{load_language, save_language};
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path();
    assert_eq!(load_language(data).unwrap(), None);
    save_language(data, None, true).unwrap();
    assert_eq!(load_language(data).unwrap(), Some(true));
    assert!(save_language(data, None, false).is_err());
    assert_eq!(load_language(data).unwrap(), Some(true));
    save_language(data, Some(true), false).unwrap();
    assert_eq!(load_language(data).unwrap(), Some(false));
    assert!(library::load(data).unwrap().is_none());
    fs::write(data.join("language-v1.json"), b"invalid").unwrap();
    assert!(save_language(data, Some(false), true).is_err());
    assert_eq!(fs::read(data.join("language-v1.json")).unwrap(), b"invalid");
}

#[test]
fn consolidated_shorekeeper_requires_both_markers_and_one_layout() {
    let temp = tempfile::tempdir().unwrap();
    let mods = root(temp.path());
    let outer = mods.join("Shorekeeper-1.0");
    let base = outer.join("Modules");
    for name in [
        "Shorekeeper-1.0",
        "Azazel-Focus-16",
        "Azazel-E01-Equipo",
        "Azazel-GuideButtons",
        "Azazel-P01-Shorekeeper",
        "Azazel-Podcast-P31",
        "Azazel-Store-ST01",
        "Azazel-T01-Terminal",
        "WuWaUI-H02-Fondos",
    ] {
        fs::create_dir_all(base.join(name)).unwrap();
    }
    let inner = base.join("Shorekeeper-1.0");
    fs::write(
        inner.join("Atlas.ini"),
        "namespace = AzazelCanvasECOFORINVOVRWPNCHAIN",
    )
    .unwrap();
    fs::write(outer.join("azazel.pack"), "shorekeeper\r\nversion=1.0\r\n").unwrap();
    let marker = inner.join("azazel.pack");
    fs::write(&marker, "shorekeeper\nversion=2.0").unwrap();
    assert!(library::scan(&mods).unwrap().packs.is_empty());
    fs::write(&marker, "shorekeeper\nversion=1.0\n").unwrap();
    let inv = library::scan_cards(&mods, None).unwrap();
    assert_eq!(inv.packs.len(), 1);
    assert_eq!(inv.packs[0].folder, outer);
    assert_eq!(inv.packs[0].id, "azazel.shorekeeper");
    assert!(inv.packs[0].consolidated);
    assert!(inv.packs[0].cover.is_none());
    let renamed = mods.join("Azazel-Shorekeeper");
    fs::rename(&outer, &renamed).unwrap();
    let current = library::scan_cards(&mods, Some(&inv)).unwrap();
    assert_eq!(current.packs.len(), 1);
    assert_eq!(current.packs[0].id, inv.packs[0].id);
    assert_eq!(current.packs[0].destinations, inv.packs[0].destinations);
    assert_eq!(current.packs[0].folder, renamed);
    fs::create_dir(&outer).unwrap();
    assert!(library::scan(&mods).unwrap().packs.is_empty());
    fs::remove_dir(&outer).unwrap();
    fs::write(
        renamed.join("Atlas.ini"),
        "namespace = AzazelCanvasECOFORINVOVRWPNCHAIN",
    )
    .unwrap();
    let mixed = library::scan(&mods).unwrap();
    assert!(mixed.packs.is_empty());
    assert!(!mixed.issues.is_empty());
}

#[test]
fn only_unversioned_azazel_folders_supply_pinned_collections() {
    let temp = tempfile::tempdir().unwrap();
    let mods = root(temp.path());
    let old = fixture(&mods, "Carmelia", "carmelia");
    let mut prefs = Preferences::default();
    prefs.reconcile(&library::scan(&mods).unwrap());
    prefs
        .overrides
        .insert("GB".into(), "azazel.carmelia".into());
    let foreign = mods.join("Other-Carmelia");
    fs::rename(&old, &foreign).unwrap();
    fixture(&mods, "Carmelia-1.0", "carmelia");
    fixture(&mods, "Focus-16", "focus");
    assert!(library::scan(&mods).unwrap().packs.is_empty());
    fs::rename(foreign, old).unwrap();
    let current = library::scan(&mods).unwrap();
    assert_eq!(prefs.providers(&current, 5)["GB"], "azazel.carmelia");
    fixture(&mods, "Carmelia-copy", "carmelia");
    let both = library::scan(&mods).unwrap();
    assert_eq!(both.packs.len(), 2);
    assert!(both.packs.iter().all(|p| p.duplicate));
    assert!(prefs.providers(&both, 5).is_empty());
}

#[test]
fn four_collections_skip_hidden_or_incomplete_providers_without_reordering() {
    let temp = tempfile::tempdir().unwrap();
    let mods = root(temp.path());
    for id in ["four", "three", "two", "one"] {
        fixture(&mods, id, id);
    }
    let inv = library::scan(&mods).unwrap();
    assert_eq!(inv.packs.len(), 4);
    let mut prefs = Preferences::default();
    prefs.reconcile(&inv);
    let auto = prefs.providers(&inv, 77);
    assert_eq!(auto.len(), 2);
    assert!(!auto.contains_key("FOR"));
    prefs.move_to("azazel.two", "azazel.four");
    assert_eq!(prefs.providers(&library::scan(&mods).unwrap(), 77), auto);
    prefs.priority = true;
    let order = prefs.order.clone();
    prefs.hidden.insert("azazel.two".into());
    assert_eq!(prefs.providers(&inv, 77)["GB"], "azazel.four");
    prefs.hidden.clear();
    assert_eq!(prefs.order, order);
    assert_eq!(prefs.providers(&inv, 77)["GB"], "azazel.two");
    fs::remove_file(mods.join("Azazel-two").join("Nav.dds")).unwrap();
    let partial = library::scan(&mods).unwrap();
    assert_eq!(prefs.providers(&partial, 77)["GB"], "azazel.four");
    assert_eq!(prefs.providers(&partial, 77)["ST01"], "azazel.two");
    prefs.overrides.insert("ST01".into(), "azazel.three".into());
    assert_eq!(prefs.providers(&partial, 77)["ST01"], "azazel.three");
    fs::rename(mods.join("Azazel-three"), temp.path().join("withdrawn")).unwrap();
    let reduced = library::scan(&mods).unwrap();
    prefs.reconcile(&reduced);
    assert_eq!(prefs.providers(&reduced, 77)["ST01"], "azazel.two");
    assert_eq!(prefs.overrides["ST01"], "azazel.three");
    assert!(
        reduced
            .packs
            .iter()
            .all(|p| p.destinations["H06B"] == State::Off)
    );
}

#[test]
fn empty_invalid_unknown_and_duplicate_installations_are_distinct() {
    let temp = tempfile::tempdir().unwrap();
    let mods = root(temp.path());
    fs::create_dir(mods.join("Foreign")).unwrap();
    fs::write(mods.join("Foreign").join("azazel.pack"), "shorekeeper").unwrap();
    let empty = library::scan(&mods).unwrap();
    assert!(empty.packs.is_empty() && empty.issues.is_empty());
    fixture(&mods, "A", "same");
    fixture(&mods, "B", "same");
    let inv = library::scan(&mods).unwrap();
    assert!(inv.packs.iter().all(|p| p.duplicate && !p.available("GB")));
    let loader = mods.parent().unwrap().join("d3dx.ini");
    fs::write(loader, "[Include]\n; include_recursive = Mods\n").unwrap();
    assert!(matches!(library::scan(&mods), Err(Problem::Invalid(_))));
}
#[test]
fn preferences_reject_a_stale_writer() {
    let temp = tempfile::tempdir().unwrap();
    let mut first = Preferences::default();
    library::save(temp.path(), &None, &first).unwrap();
    let saved = library::load(temp.path()).unwrap();
    first.priority = true;
    library::save(temp.path(), &saved, &first).unwrap();
    assert!(library::save(temp.path(), &saved, &Preferences::default()).is_err());
    assert_eq!(library::load(temp.path()).unwrap(), Some(first));
}

#[test]
fn pinned_provider_never_borrows_another_collections_artwork() {
    let temp = tempfile::tempdir().unwrap();
    let mods = root(temp.path());
    fixture(&mods, "One", "one");
    fixture(&mods, "Two", "two");
    let mut inv = library::scan(&mods).unwrap();
    inv.packs[0].legacy = true;
    let mut prefs = Preferences {
        priority: true,
        ..Default::default()
    };
    prefs.reconcile(&inv);
    let one = Some("azazel.one");
    prefs.overrides.insert("ST01".into(), "azazel.two".into());
    let pinned = prefs.artwork_provider(&inv, 3, one, "ST01").unwrap();
    assert_eq!(pinned.id, "azazel.two");
    assert!(pinned.read_preview("ST01").is_err());
    assert_eq!(
        prefs
            .preview_provider(&inv, 3, one, "ST01", true)
            .unwrap()
            .id,
        "azazel.one"
    );
    assert_eq!(prefs.providers(&inv, 3)["ST01"], "azazel.two");
    assert_eq!(
        prefs.artwork_provider(&inv, 3, one, "GB").unwrap().id,
        "azazel.one"
    );
    assert_eq!(
        prefs.artwork_provider(&inv, 3, one, "FOR").unwrap().id,
        "azazel.one"
    );
    prefs.hidden.insert("azazel.two".into());
    assert!(prefs.suspended(&inv, "ST01"));
    assert_eq!(
        prefs.artwork_provider(&inv, 3, one, "ST01").unwrap().id,
        "azazel.one"
    );
    assert_eq!(prefs.providers(&inv, 3)["ST01"], "azazel.one");
    prefs.hidden.clear();
    assert!(!prefs.suspended(&inv, "ST01"));
    assert_eq!(prefs.providers(&inv, 3)["ST01"], "azazel.two");
    assert_eq!(
        prefs.artwork_provider(&inv, 3, one, "ST01").unwrap().id,
        "azazel.two"
    );
    inv.packs.pop();
    assert_eq!(prefs.providers(&inv, 3)["ST01"], "azazel.one");
    assert!(prefs.suspended(&inv, "ST01"));
    assert_eq!(
        prefs.artwork_provider(&inv, 3, one, "ST01").unwrap().id,
        "azazel.one"
    );
    prefs.overrides.remove("ST01");
    assert_eq!(
        prefs.artwork_provider(&inv, 3, one, "ST01").unwrap().id,
        "azazel.one"
    );
}

fn rgba_dds(w: u32, h: u32) -> Vec<u8> {
    let mut bytes = vec![0u8; 148 + (w * h * 4) as usize];
    bytes[..4].copy_from_slice(b"DDS ");
    bytes[84..88].copy_from_slice(b"DX10");
    for (offset, value) in [
        (4, 124u32),
        (12, h),
        (16, w),
        (28, 1),
        (76, 32),
        (128, 91),
        (132, 3),
        (140, 1),
    ] {
        bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    bytes
}

#[test]
fn independent_chain_reads_only_the_selected_bound_dds() {
    let temp = tempfile::tempdir().unwrap();
    let mods = root(temp.path());
    let mut bytes = rgba_dds(1024, 1888);
    for (id, red) in [("one", 22), ("two", 211)] {
        let dir = fixture(&mods, id, id);
        let index = dir.join("azazel.collection.json");
        let mut spec: serde_json::Value =
            serde_json::from_slice(&fs::read(&index).unwrap()).unwrap();
        spec["destinations"]["C3a"] = true.into();
        fs::write(index, spec.to_string()).unwrap();
        let ini = dir.join("Azazel.ini");
        let rules = fs::read_to_string(&ini).unwrap() + "[ResourceC3a]\nfilename=C3a.dds\n";
        fs::write(ini, rules).unwrap();
        for pixel in bytes[148..].chunks_exact_mut(4) {
            pixel.copy_from_slice(&[7, 10, red, 128]);
        }
        fs::write(dir.join("C3a.dds"), &bytes).unwrap();
    }
    let inv = library::scan(&mods).unwrap();
    let prefs = Preferences::default();
    let pack = prefs
        .artwork_provider(&inv, 0, Some("azazel.two"), "C3a")
        .unwrap();
    let scene = pack.read_preview("C3a").unwrap();
    assert_eq!(scene.anchor, Some(3776));
    let image = image::load_from_memory(&scene.preview.unwrap())
        .unwrap()
        .to_rgba8();
    assert_eq!(image.dimensions(), (512, 944));
    assert_eq!(image.get_pixel(0, 0).0, [211, 10, 7, 128]);
    assert!(pack.read_preview("H06B").is_err());
    assert!(pack.read_preview("P01").is_err());
    let ini = pack.folder.join("Azazel.ini");
    let rules = fs::read_to_string(&ini).unwrap();
    fs::write(&ini, rules.replace("C3a.dds", "..\\Azazel-one\\C3a.dds")).unwrap();
    assert!(pack.read_preview("C3a").is_err());
    assert_eq!(fs::read(pack.folder.join("C3a.dds")).unwrap(), bytes);
}

fn core_fixture(mods: &Path) -> (PathBuf, serde_json::Value) {
    use serde_json::json;
    use sha2::{Digest, Sha256};
    let core = mods.join("Azazel-Core");
    fs::create_dir(&core).unwrap();
    let rule = b"; synthetic Core";
    fs::write(core.join("Core.ini"), rule).unwrap();
    let mut runtime = json!({
        "schema":1, "profile":"azazel-core-v1", "future":true, "collections":[], "owners":{},
        "files":{"Core.ini":format!("{:X}", Sha256::digest(rule))},
        "loading":[]
    });
    for slide in ["H01", "H02", "H03", "H04", "H05", "H06", "H06B"] {
        for pack in ["azazel.lucy", "azazel.shorekeeper"] {
            runtime["loading"]
                .as_array_mut()
                .unwrap()
                .push(json!({"pack":pack,"slide":slide}));
        }
    }
    for (key, _) in library::GLOBALS {
        runtime["owners"][key] = json!(if key == "T01" {
            "azazel.lucy"
        } else {
            "azazel.shorekeeper"
        });
    }
    for name in ["Shorekeeper", "Lucy"] {
        let folder = format!("Azazel-{name}");
        let dir = mods.join(&folder);
        let nested = name == "Shorekeeper";
        let mut pack = json!({
            "id":format!("azazel.{}",name.to_lowercase()), "folder":folder,
            "name":name, "character":name, "version":"1.0", "destinations":{},
            "anchors":{"O1":3776, "W1":if nested {3770} else {3776},
                       "E3":if nested {3704} else {3776}, "C3a":3776}
        });
        for key in azazel_canvas::adaptive::SCENES
            .into_iter()
            .map(|s| s.0)
            .chain(["P01"])
        {
            let file = if nested {
                format!(r"Modules\Art\{key}.dds")
            } else {
                format!("{key}.dds")
            };
            let path = dir.join(&file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            if key == "P01" {
                let mut bytes = rgba_dds(8, 16);
                bytes[148..].fill(if nested { 255 } else { 160 });
                fs::write(path, bytes).unwrap();
            } else {
                use std::io::Write;
                let panel = azazel_canvas::adaptive::is_panel(key);
                let (w, h, layers) = if panel { (2048u32, 3776u32, 1u32) } else { (3840, 1080, 2) };
                let mut header = rgba_dds(0, 0);
                for (offset, value) in [(12, h), (16, w), (140, layers)] {
                    header[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
                }
                let mut file = fs::File::create(path).unwrap();
                file.write_all(&header).unwrap();
                file.set_len(148 + u64::from(w * h * layers * 4)).unwrap();
            }
            pack["destinations"][key] = file.into();
        }
        pack["schema"] = 1.into();
        pack["detectors"] = json!({"future":"metadata"});
        fs::write(dir.join("azazel.provider.json"), pack.to_string()).unwrap();
        runtime["collections"].as_array_mut().unwrap().push(pack);
    }
    let path = core.join("azazel.runtime.json");
    fs::write(&path, runtime.to_string()).unwrap();
    (path, runtime)
}

#[test]
fn core_reports_missing_assignments_and_empty_loading_once_even_without_owners() {
    let temp = tempfile::tempdir().unwrap();
    let mods = root(temp.path());
    let (path, mut runtime) = core_fixture(&mods);
    runtime["loading"] = serde_json::json!([]);
    runtime["owners"].as_object_mut().unwrap().remove("GB");
    for empty in [false, true] {
        if empty {
            runtime["owners"] = serde_json::json!({});
        }
        fs::write(&path, runtime.to_string()).unwrap();
        let issues = library::scan(&mods).unwrap().issues;
        let missing = if empty { library::GLOBALS.len() } else { 1 };
        assert_eq!(issues.len(), missing + 1);
        for (key, _) in library::GLOBALS {
            let prefix = format!("{key} · ");
            assert_eq!(issues.iter().filter(|s| s.starts_with(&prefix)).count(),
                       usize::from(empty || key == "GB"));
        }
        let loading = azazel_canvas::i18n::text("No loading screens assigned", "No se asignaron pantallas de carga");
        assert_eq!(issues.iter().filter(|s| s.as_str() == loading).count(), 1);
    }
}

#[test]
fn core_diagnosis_distinguishes_truncation_missing_data_and_an_unknown_game_state() {
    let temp = tempfile::tempdir().unwrap();
    let mods = root(temp.path());
    core_fixture(&mods);
    let path = mods.join(r"Azazel-Lucy\GB.dds");
    fs::OpenOptions::new().write(true).open(&path).unwrap().set_len(149).unwrap();
    assert_eq!(library::diagnose(&mods)["status"], "file_error");
    fs::write(&path, [0; 148]).unwrap();
    let bad = library::diagnose(&mods);
    assert_eq!(bad["status"], "incompatible");
    assert!(bad["error"].as_str().unwrap().contains("azazel.lucy"));
    assert!(bad["error"].as_str().unwrap().contains("GB.dds"));
    fs::remove_file(path).unwrap();
    let missing = library::diagnose(&mods);
    assert_eq!(missing["status"], "file_error");
    assert_eq!(missing["game_verified"], false);
    assert_eq!(missing["signals"]["draw"], "unverified");
    assert!(missing["active_provider"].is_null());
}

#[test]
fn normal_startup_uses_the_saved_folder_and_respects_disconnect() {
    let temp = tempfile::tempdir().unwrap();
    let mods = root(temp.path());
    let data = temp.path().join("settings");
    let previous = data.join("mods-folder.json");
    let old = azazel_canvas::installed::Preference {
        folder: Some(mods.clone()),
    };
    azazel_canvas::installed::store(&previous, &old).unwrap();
    assert_eq!(library::core_folder(&data).unwrap(), None);
    core_fixture(&mods);
    assert_eq!(library::core_folder(&data).unwrap(), Some(mods));
    library::save(&data, &None, &Preferences::default()).unwrap();
    assert_eq!(library::core_folder(&data).unwrap(), None);
    assert_eq!(
        azazel_canvas::installed::load(&previous).unwrap(),
        Some(old)
    );
}

#[test]
fn core_reads_declared_assets_and_disk_owners_without_legacy_rules() {
    let temp = tempfile::tempdir().unwrap();
    let mods = root(temp.path());
    let (_, runtime) = core_fixture(&mods);
    let inv = library::scan_cards(&mods, None).unwrap();
    assert!(inv.issues.is_empty());
    assert_eq!(inv.packs.len(), 2);
    assert!(inv.packs.iter().all(|p| !p.legacy && p.cover.is_some()));
    assert_ne!(inv.packs[0].cover, inv.packs[1].cover);
    let mut prefs = Preferences::default();
    prefs.reconcile(&inv);
    prefs.overrides.insert("GB".into(), "azazel.lucy".into());
    assert_eq!(prefs.providers(&inv, 3)["GB"], "azazel.shorekeeper");
    assert_eq!(prefs.providers(&inv, 5)["T01"], "azazel.lucy");
    assert_eq!(inv.core.as_ref().unwrap().loading[12].slide, "H06B");
    assert_eq!(
        serde_json::to_value(&inv.core.as_ref().unwrap().loading).unwrap(),
        runtime["loading"]
    );
    prefs.hidden.insert("azazel.shorekeeper".into());
    assert!(!prefs.providers(&inv, 3).contains_key("GB"));
    let lucy = prefs
        .preview_provider(&inv, 3, Some("azazel.lucy"), "GB", true)
        .unwrap();
    assert!(lucy.available("GB") && !lucy.assignable("GB"));
    let shore = inv
        .packs
        .iter()
        .find(|p| p.id == "azazel.shorekeeper")
        .unwrap();
    assert_eq!(shore.core.as_ref().unwrap().anchors["E3"], 3704);
    assert_eq!(lucy.core.as_ref().unwrap().anchors["E3"], 3776);
    fs::write(
        shore.folder.join(r"Modules\Art\C3a.dds"),
        rgba_dds(1024, 1888),
    )
    .unwrap();
    assert_eq!(shore.read_preview("C3a").unwrap().anchor, Some(3776));
    let (base, subject, anchor) = shore.preview_layers("C3a").unwrap();
    assert_eq!(base.dimensions(), (512, 944));
    assert!(subject.is_none());
    assert_eq!(anchor, Some(3776));
    fs::write(shore.folder.join("azazel.provider.json"), b"{}").unwrap();
    assert!(shore.read_preview("C3a").is_err());
    assert!(library::scan(&mods).is_err());
}

#[test]
fn core_rejects_conflicts_unsafe_paths_changed_files_and_invalid_references() {
    use serde_json::json;
    let temp = tempfile::tempdir().unwrap();
    let mods = root(temp.path());
    let (path, original) = core_fixture(&mods);
    let check = |value: serde_json::Value| {
        fs::write(&path, value.to_string()).unwrap();
        assert!(library::scan(&mods).is_err());
    };
    for (field, value) in [
        ("/schema", json!(2)),
        ("/collections/1", original["collections"][0].clone()),
        ("/owners/T01", json!("azazel.missing")),
        ("/loading/0/slide", json!("T01")),
        ("/loading/0/pack", json!("azazel.missing")),
        ("/loading/0", original["loading"][1].clone()),
    ] {
        let mut changed = original.clone();
        *changed.pointer_mut(field).unwrap() = value;
        check(changed);
    }
    let mut bad = original.clone();
    bad["files"][r"..\Core.ini"] = original["files"]["Core.ini"].clone();
    check(bad);
    let provider = mods.join(r"Azazel-Lucy\azazel.provider.json");
    let restore = fs::read(&provider).unwrap();
    for file in [
        r"..\Azazel-Lucy\GB.dds",
        r"C:\GB.dds",
        "GB.dds:other.dds",
        "CON.dds",
    ] {
        let mut changed = original.clone();
        changed["collections"][1]["destinations"]["GB"] = file.into();
        let mut mirror = changed["collections"][1].clone();
        mirror["schema"] = 1.into();
        fs::write(&provider, mirror.to_string()).unwrap();
        check(changed);
    }
    fs::write(provider, restore).unwrap();
    let repeated =
        original
            .to_string()
            .replacen("\"owners\":{", "\"owners\":{\"GB\":\"azazel.lucy\",", 1);
    fs::write(&path, repeated).unwrap();
    assert!(library::scan(&mods).is_err());
    fs::write(path, original.to_string()).unwrap();
    assert!(library::scan(&mods).is_ok());
    fs::hard_link(mods.join(r"Azazel-Lucy\GB.dds"), temp.path().join("alias")).unwrap();
    assert!(library::scan(&mods).is_err());
    fs::remove_file(temp.path().join("alias")).unwrap();
    fs::write(mods.join(r"Azazel-Core\Core.ini"), b"changed").unwrap();
    assert!(library::scan(&mods).is_err());
}

#[cfg(feature = "connected")]
#[test]
fn core_cli_reports_disk_only_and_blocks_legacy_reviews_even_when_broken() {
    use library::pair::{self, Mode};
    let temp = tempfile::tempdir().unwrap();
    let mods = root(temp.path());
    let (path, runtime) = core_fixture(&mods);
    let doc = pair::inventory_document(&mods).unwrap();
    assert_eq!(doc["profile"], "azazel-core-v1");
    assert_eq!(doc["owners"], runtime["owners"]);
    assert_eq!(doc["loading"], runtime["loading"]);
    assert_eq!(doc["read_only"], true);
    assert_eq!(doc["game_verified"], false);
    assert!(doc["active_provider"].is_null());
    let prefs = Preferences {
        folder: Some(mods.clone()),
        ..Default::default()
    };
    let data = temp.path().join("data");
    for broken in [false, true] {
        if broken {
            fs::remove_file(&path).unwrap();
            assert!(pair::inventory_document(&mods).is_err());
        }
        for mode in [Mode::Standard, Mode::Live, Mode::Restore] {
            let err = pair::review(&data, &prefs, 0, mode).err().unwrap();
            assert!(err.to_string().contains("Azazel Core"));
        }
    }
    assert!(!data.exists());
}

#[test]
fn hide_all_except_restores_the_chosen_card_and_preserves_pins() {
    let temp = tempfile::tempdir().unwrap();
    let mods = root(temp.path());
    for id in ["a", "b", "c", "d"] {
        fixture(&mods, id, id);
    }
    let inv = library::scan(&mods).unwrap();
    let mut p = Preferences::default();
    p.reconcile(&inv);
    let order = p.order.clone();
    p.overrides.insert("GB".into(), "azazel.a".into());
    p.hidden.insert("azazel.c".into());
    p.hide_others(&inv, "azazel.c");
    assert_eq!(p.order, order);
    assert_eq!(p.hidden.len(), 3);
    assert!(p.suspended(&inv, "GB"));
    assert_eq!(p.providers(&inv, 88)["GB"], "azazel.c");
    p.hidden.insert("azazel.c".into());
    assert!(p.providers(&inv, 88).is_empty());
    assert!(
        p.artwork_provider(&inv, 88, Some("azazel.c"), "FOR")
            .is_err()
    );
    p.folder = Some(mods);
    p.priority = true;
    p.hidden.insert("azazel.absent".into());
    let data = temp.path().join("preferences");
    library::save(&data, &None, &p).unwrap();
    let saved = library::load(&data).unwrap();
    let mut p = saved.clone().unwrap();
    assert_eq!(p.hidden_count(&inv), 4);
    p.unhide_all(&inv);
    assert_eq!(p.hidden_count(&inv), 0);
    assert_eq!(p.hidden, ["azazel.absent".to_owned()].into());
    assert_eq!(p.order, order);
    assert!(p.priority);
    assert_eq!(p.overrides["GB"], "azazel.a");
    assert_eq!(library::load(&data).unwrap(), saved);
    library::save(&data, &saved, &p).unwrap();
    assert_eq!(library::load(&data).unwrap(), Some(p.clone()));
    assert!(library::save(&data, &saved, &saved.clone().unwrap()).is_err());
    assert_eq!(p.providers(&inv, 88)["GB"], "azazel.a");
    assert!(!p.suspended(&inv, "GB"));
}

#[test]
fn covers_follow_the_declared_pack_and_refresh_without_borrowing_art() {
    let temp = tempfile::tempdir().unwrap();
    let mods = root(temp.path());
    let a = fixture(&mods, "a", "a");
    fixture(&mods, "b", "b");
    let index = a.join("azazel.collection.json");
    let mut spec: serde_json::Value = serde_json::from_slice(&fs::read(&index).unwrap()).unwrap();
    spec["destinations"]["P01"] = true.into();
    fs::write(index, spec.to_string()).unwrap();
    let ini = a.join("Azazel.ini");
    let rules = fs::read_to_string(&ini).unwrap() + "[ResourceP01]\nfilename=P01.dds\n";
    fs::write(&ini, &rules).unwrap();
    let mut bytes = vec![0u8; 148 + 464 * 920 * 2];
    bytes[..4].copy_from_slice(b"DDS ");
    bytes[84..88].copy_from_slice(b"DX10");
    for (i, v) in [
        (4, 124u32),
        (12, 920),
        (16, 464),
        (28, 1),
        (76, 32),
        (128, 98),
        (132, 3),
        (140, 2),
    ] {
        bytes[i..i + 4].copy_from_slice(&v.to_le_bytes());
    }
    let file = a.join("P01.dds");
    let mut previous = None;
    for channel in [0, 1] {
        for (i, block) in bytes[148..148 + 464 * 920].chunks_exact_mut(16).enumerate() {
            let mut bits = 64u128;
            if i / 116 >= 10 {
                bits |= (127u128 << 49) | (127u128 << (7 + channel * 14));
            }
            block.copy_from_slice(&bits.to_le_bytes());
        }
        fs::write(&file, &bytes).unwrap();
        let inv = library::scan_cards(&mods, previous.as_ref()).unwrap();
        let tile = image::load_from_memory(inv.packs[0].cover.as_ref().unwrap().thumbnail())
            .unwrap()
            .to_rgba8();
        assert_eq!(tile.dimensions(), (160, 160));
        assert_eq!(tile.get_pixel(80, 0)[channel], 254);
        assert!(inv.packs[1].cover.is_none());
        previous = Some(inv);
    }
    let mut raw = bytes[..148].to_vec();
    for (offset, value) in [(12, 16u32), (16, 8), (128, 91), (140, 1)] {
        raw[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    raw.extend([12, 45, 200, 255].repeat(8 * 16));
    fs::write(&file, &raw).unwrap();
    let fresh = library::scan_cards(&mods, previous.as_ref()).unwrap();
    let tile = image::load_from_memory(fresh.packs[0].cover.as_ref().unwrap().thumbnail())
        .unwrap()
        .to_rgba8();
    assert_eq!(tile.get_pixel(80, 80).0, [200, 45, 12, 255]);
    assert!(fresh.packs[1].cover.is_none());
    fs::write(ini, rules.replace("P01.dds", "..\\Azazel-b\\P01.dds")).unwrap();
    assert!(
        library::scan_cards(&mods, previous.as_ref()).unwrap().packs[0]
            .cover
            .is_none()
    );
}
