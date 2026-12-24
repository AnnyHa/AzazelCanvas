use azazel_canvas::installed::{self, MARKER, Preference};
use std::{fs, process::Command};

#[test]
fn podcast_requires_the_active_p31_binding_and_texture_outside_character_versions() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    let pack = root.join("Shorekeeper");
    fs::create_dir(&pack).unwrap();
    fs::write(pack.join(MARKER), installed::CHARACTER).unwrap();
    let p = root.join("Azazel-Podcast-P31");
    fs::create_dir(&p).unwrap();
    let ini = p.join("Podcast.ini");
    let rules = "\u{feff}namespace = AzazelPodcastP31\r\n\
                 [ResourceP31]\nfilename = P31.dds\n\
                 [FilterP3140c0c0c060400020]\nmatch_dhash = 40c0c0c060400020\n\
                 [ShaderOverrideSurvey1]\nhash = abcdef01\n\
                 [CommandListGeneral]\nps-t[FilterP3140c0c0c060400020] = ref ResourceP31\n";
    fs::write(&ini, rules).unwrap();
    assert!(!installed::scan(root).unwrap().podcast);
    fs::write(p.join("P31.dds"), b"art").unwrap();
    let inv = installed::scan(root).unwrap();
    assert!(inv.podcast);
    assert_eq!(inv.packs.len(), 1);
    for invalid in [
        rules.replace("filename = P31.dds", "filename = other.dds"),
        rules.replace("match_dhash", "; match_dhash"),
        rules.replace("ref ResourceP31", "ref ResourceOther"),
        rules.replace("[ResourceP31]", "[ResourceOther]"),
    ] {
        fs::write(&ini, invalid).unwrap();
        assert!(!installed::scan(root).unwrap().podcast);
    }
}

#[test]
fn versions_are_numeric_unknown_is_last_and_latest_ties_remain_visible() {
    let t = tempfile::tempdir().unwrap();
    for (name, version) in [
        ("A", "1.9"),
        ("B", "1.10"),
        ("C", "1.10"),
        ("D", ""),
        ("E", "1.no"),
    ] {
        let p = t.path().join(name);
        fs::create_dir(&p).unwrap();
        fs::write(
            p.join(MARKER),
            if version.is_empty() {
                "shorekeeper\n".into()
            } else {
                format!("shorekeeper\nversion={version}\n")
            },
        )
        .unwrap();
    }
    let inventory = installed::scan(t.path()).unwrap();
    assert_eq!(
        inventory
            .packs
            .iter()
            .map(|p| p.version.map(|v| v.to_string()))
            .collect::<Vec<_>>(),
        [
            Some("1.10".into()),
            Some("1.10".into()),
            Some("1.9".into()),
            None
        ]
    );
}

#[test]
fn inventory_tracks_installations_by_folder_without_reading_or_owning_the_art() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("Mods");
    let other = temp.path().join("outside");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join(MARKER), "shorekeeper").unwrap();
    fs::create_dir(&root).unwrap();
    let plain = root.join("arbitrary name");
    fs::create_dir(&plain).unwrap();
    fs::write(plain.join("FOR.dds"), b"edited artwork").unwrap();
    let junction = root.join("redirect");
    assert!(
        Command::new("cmd")
            .args(["/d", "/c", "mklink", "/J"])
            .arg(&junction)
            .arg(&other)
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(installed::scan(&junction).is_err());
    assert!(installed::scan(&root).unwrap().packs.is_empty());
    fs::write(plain.join(MARKER), b"unknown").unwrap();
    assert!(installed::scan(&root).unwrap().packs.is_empty());
    fs::write(plain.join(MARKER), installed::CHARACTER).unwrap();
    let second = root.join("duplicate");
    fs::create_dir(&second).unwrap();
    fs::write(second.join(MARKER), installed::CHARACTER).unwrap();
    let inv = installed::scan(&root).unwrap();
    assert_eq!(inv.packs.len(), 2);
    assert_eq!(inv.packs[0].destinations, ["Forte (legacy strip)"]);
    fs::write(plain.join("FOR.dds"), b"changed again").unwrap();
    let renamed = root.join("renamed");
    fs::rename(&plain, &renamed).unwrap();
    fs::rename(&second, temp.path().join("withdrawn")).unwrap();
    assert_eq!(installed::scan(&root).unwrap().packs[0].folder, renamed);
    assert_eq!(fs::read(renamed.join("FOR.dds")).unwrap(), b"changed again");
    let settings = temp.path().join("app").join("mods.json");
    assert_eq!(installed::load(&settings).unwrap(), None);
    installed::store(&settings, &Preference::default()).unwrap();
    assert_eq!(
        installed::load(&settings).unwrap(),
        Some(Preference::default())
    );
    let pref = Preference {
        folder: Some(root.clone()),
    };
    installed::store(&settings, &pref).unwrap();
    fs::rename(&root, temp.path().join("offline")).unwrap();
    assert_eq!(installed::load(&settings).unwrap(), Some(pref));
    assert!(installed::scan(&root).is_err());
}
