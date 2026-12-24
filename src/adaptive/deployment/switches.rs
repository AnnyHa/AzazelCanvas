use super::*;
use crate::i18n::text;
use std::collections::BTreeSet;
use std::os::windows::fs::OpenOptionsExt;

const MARKER: &str = "; Azazel Canvas | disabled: ";
const LIMIT: u64 = 2 * 1024 * 1024;
type Disabled = BTreeSet<String>;
pub(super) struct Change {
    pub key: PathBuf,
    pub enabling: bool,
    texture_hash: String,
}

pub fn can_switch(id: &str) -> bool {
    matches!(
        id,
        "T01"
            | "E01"
            | "DBB"
            | "SYN"
            | "FOR"
            | "INV"
            | "ST01"
            | "P31"
            | "A99"
            | "GB"
            | "O1"
            | "W1"
            | "E3"
            | "C3a"
    )
}

fn conflict() -> io::Error {
    io::Error::other(text(
        "Rules differ from the verified version. Nothing was replaced.",
        "Las reglas difieren de la versión verificada. No se reemplazó nada.",
    ))
}

fn approved(reference: &Path, folder: &str, ini: &str) -> io::Result<String> {
    if folder == FOCUS && ini == "Focus.ini" {
        let dir = reference.join("before-expanded");
        let _guard = pin(&dir)?;
        Ok(hash(&safe_read(&dir.join(ini), LIMIT)?))
    } else {
        baseline(reference, &Path::new(folder).join(ini))
    }
}

// Match complete instructions, never hashes, partial identifiers or fallback resources.
fn guard(body: &mut String, block: &str, count: usize, off: &str, team: bool) -> io::Result<()> {
    let source = format!("\n{block}\n");
    if body.matches(&source).count() != count {
        return Err(conflict());
    }
    let indent = &block[..block.len() - block.trim_start().len()];
    let nested = block
        .lines()
        .map(|line| format!("    {line}"))
        .collect::<Vec<_>>()
        .join("\n");
    let gated = if team {
        format!(
            "\n{indent}if {off}\n{indent}    $coast = 1\n{indent}else\n{nested}\n{indent}endif\n"
        )
    } else {
        format!("\n{indent}if {off}\n{nested}\n{indent}endif\n")
    };
    *body = body.replace(&source, &gated);
    Ok(())
}

fn build(original: &[u8], folder: &str, ini: &str, disabled: &Disabled) -> io::Result<Vec<u8>> {
    if disabled.is_empty() {
        return Ok(original.to_vec());
    }
    let raw = std::str::from_utf8(original).map_err(io::Error::other)?;
    let newline = if raw.contains("\r\n") { "\r\n" } else { "\n" };
    let mut body = raw.replace("\r\n", "\n");
    if body.contains('\r') || body.replace('\n', newline) != raw || body.contains(MARKER) {
        return Err(conflict());
    }
    let mut team = Vec::new();
    for id in disabled {
        if !can_switch(id) || route(id)? != (folder, ini) {
            return Err(conflict());
        }
        let (block, count) = match id.as_str() {
            "DBB" => {
                team.push("$previous == 2");
                continue;
            }
            "SYN" => {
                team.push("$previous == 3");
                continue;
            }
            "E01" => {
                team.push("($previous != 2 && $previous != 3)");
                continue;
            }
            "T01" => ("handling = skip\nrun = CommandListT01Draw", 2),
            "A99" => (
                "    handling = skip\n    ps-t100 = ResourceA99\n    run = CustomShaderAdaptive",
                1,
            ),
            "ST01" => (
                "    handling = skip\n    ps-t100 = ResourceWideST01\n    run = CustomShader\\AzazelFocus16\\Adaptive",
                1,
            ),
            "P31" => (
                "    handling = skip\n    ps-t100 = ResourceWideP31\n    run = CustomShader\\AzazelFocus16\\Adaptive",
                1,
            ),
            "FOR" => (
                "    handling = skip\n    run = CommandListForteScreenTest",
                1,
            ),
            "INV" => (
                "    handling = skip\n    ps-t100 = ResourceWideINV\n    run = CustomShader\\AzazelFocus16\\Adaptive",
                2,
            ),
            "GB" => (
                "    handling = skip\n    ps-t100 = ResourceFocusGuide\n    run = CustomShader\\AzazelFocus16\\Adaptive",
                2,
            ),
            "O1" => ("    run = CommandListAreaOverview", 1),
            "W1" => ("    handling = skip\n    run = CommandListAreaWeapon", 1),
            "E3" => ("    handling = skip\n    run = CommandListEchoPanel", 2),
            "C3a" => (
                "        w93 = 3776\n        ps-t100 = ResourceChainPanel\n        run = CustomShaderVertical\n        w93 = 0",
                1,
            ),
            _ => return Err(conflict()),
        };
        guard(&mut body, block, count, "0 == 1", false)?;
    }
    if !team.is_empty() {
        // Both texture hooks must still arm the detector, including on a native draw.
        guard(
            &mut body,
            "    handling = skip\n    run = CommandListE01Draw",
            2,
            &team.join(" || "),
            true,
        )?;
    }
    let ids = disabled.iter().cloned().collect::<Vec<_>>().join(",");
    Ok(format!("{MARKER}{ids}\n{body}")
        .replace('\n', newline)
        .into_bytes())
}

pub(super) fn canonical(
    mods: &Path,
    reference: &Path,
    history: &Path,
    folder: &str,
    ini: &str,
) -> io::Result<(Vec<u8>, Disabled)> {
    let bytes = safe_read(&mods.join(folder).join(ini), LIMIT)?;
    if let Some(last) = receipt(history, ini)? {
        let digest = hash(&bytes);
        if digest != last.after && digest != last.before {
            return Err(conflict());
        }
    }
    if !bytes.starts_with(MARKER.as_bytes()) {
        return Ok((bytes, Disabled::new()));
    }

    let first = std::str::from_utf8(&bytes)
        .map_err(io::Error::other)?
        .lines()
        .next()
        .ok_or_else(conflict)?;
    let off: Disabled = first
        .strip_prefix(MARKER)
        .ok_or_else(conflict)?
        .split(',')
        .map(str::to_owned)
        .collect();
    let expected = approved(reference, folder, ini)?;
    let _guard = pin(history)?;
    let original = safe_read(&history.join(format!("{expected}.ini.bak")), LIMIT)?;
    if hash(&original) != expected || build(&original, folder, ini, &off)? != bytes {
        return Err(conflict());
    }
    Ok((original, off))
}

fn journal(plan: &Review, ini: &str, finished: bool) -> io::Result<()> {
    let mut state = plan.record.clone();
    if finished {
        state.before = state.after.clone();
    }
    let mut tmp = tempfile::NamedTempFile::new_in(&plan.history)?;
    serde_json::to_writer(&mut tmp, &state)?;
    tmp.as_file().sync_all()?;
    tmp.persist(plan.history.join(format!("{ini}.json")))?;
    if receipt(&plan.history, ini)?.as_ref() != Some(&state) {
        return Err(io::Error::other(text(
            "Cannot verify the rule journal. Check the installation before retrying.",
            "No se pudo verificar el registro de reglas. Revisa la instalación antes de reintentar.",
        )));
    }
    Ok(())
}

pub fn review_switch(
    root: &Path,
    mods: &Path,
    reference: &Path,
    index: usize,
) -> io::Result<Review> {
    let &(id, _) = SCENES.get(index).ok_or_else(conflict)?;
    require(
        can_switch(id),
        text(
            "Loading screens share the original draw suppression.",
            "Las cargas comparten la supresión del dibujo original.",
        ),
    )?;
    if !mods.ends_with("Mods") || root.starts_with(mods) || mods.starts_with(root) {
        return Err(conflict());
    }
    let (folder, ini) = route(id)?;
    let key = Path::new(folder).join(ini);
    let history = root
        .join("recovery")
        .join(hash(mods.as_os_str().as_encoded_bytes()));
    let modules = crate::library::verified_modules(mods, id)?;
    let _route = pin(&modules.join(folder))?;
    let _textures = pin(modules.join(texture(id)).parent().unwrap())?;
    let fingerprint = rules(&modules, reference, id, &history, true)?;
    let (original, mut disabled) = canonical(&modules, reference, &history, folder, ini)?;
    let base = approved(reference, folder, ini)?;
    if hash(&original) != base {
        return Err(conflict());
    }
    let before = hash(&build(&original, folder, ini, &disabled)?);
    let current = read_dds(&modules.join(texture(id)))?;
    check_layout(id, &current)?;
    let texture_hash = hash(&current);
    let previous = receipt(&history, id)?;
    let texture_base = baseline(reference, &texture(id))?;
    let owned = match &previous {
        None => texture_hash == texture_base,
        Some(r) => {
            r.base == texture_base
                && r.rules == fingerprint
                && (r.after == texture_hash || r.before == texture_hash)
        }
    };
    require(
        owned,
        text(
            "External texture change. Review the installation first.",
            "Cambio externo en la textura. Revisa la instalación primero.",
        ),
    )?;
    let enabling = disabled.remove(id);
    if !enabling {
        disabled.insert(id.into());
    }
    let bytes = build(&original, folder, ini, &disabled)?;
    let after = hash(&bytes);
    Ok(Review {
        id,
        mods: mods.into(),
        modules,
        reference: reference.into(),
        history,
        previous,
        record: Receipt {
            base,
            before,
            after,
            rules: fingerprint,
            stack: vec![],
            prior: vec![],
        },
        bytes,
        restoring: false,
        snapshot: None,
        switch: Some(Change {
            key,
            enabling,
            texture_hash,
        }),
    })
}

pub(super) fn commit_switch(plan: &Review, change: &Change) -> io::Result<()> {
    let target = plan.destination();
    let index = SCENES
        .iter()
        .position(|(id, _)| *id == plan.id)
        .ok_or_else(conflict)?;
    let root = plan.history.parent().unwrap().parent().unwrap();
    let _held = fs::OpenOptions::new()
        .read(true)
        .share_mode(1 | 4)
        .custom_flags(0x00200000)
        .open(&target)?;
    let fresh = review_switch(root, &plan.mods, &plan.reference, index)?;
    if fresh.modules != plan.modules
        || fresh.record != plan.record
        || fresh.previous != plan.previous
        || fresh
            .switch
            .as_ref()
            .is_none_or(|s| s.texture_hash != change.texture_hash || s.enabling != change.enabling)
    {
        return Err(conflict());
    }
    let current = safe_read(&target, LIMIT)?;
    if hash(&current) != plan.record.before {
        return Err(conflict());
    }
    let backup = plan.history.join(format!("{}.ini.bak", plan.record.before));
    if !backup.try_exists()? {
        let mut file = tempfile::NamedTempFile::new_in(&plan.history)?;
        file.write_all(&current)?;
        file.as_file().sync_all()?;
        file.persist_noclobber(&backup)?;
    }
    for digest in [&plan.record.before, &plan.record.base] {
        if hash(&safe_read(
            &plan.history.join(format!("{digest}.ini.bak")),
            LIMIT,
        )?) != *digest
        {
            return Err(conflict());
        }
    }
    let mut stage = tempfile::Builder::new()
        .prefix(".canvas-")
        .suffix(".tmp")
        .tempfile_in(target.parent().unwrap())?;
    stage.write_all(&plan.bytes)?;
    stage.as_file().sync_all()?;
    let stage = stage.into_temp_path();
    if hash(&safe_read(&stage, LIMIT)?) != plan.record.after {
        return Err(conflict());
    }
    let (_, ini) = route(plan.id)?;
    plan.verify_location()?;
    // An interrupted swap can leave either complete file. A finished swap accepts only its result.
    journal(plan, ini, false)?;
    if safe_read(&target, LIMIT)? != current {
        return Err(conflict());
    }
    stage.persist(&target)?;
    require(
        hash(&safe_read(&target, LIMIT)?) == plan.record.after,
        text(
            "Rule verification failed. Keep the backup and review the installation.",
            "No se pudo verificar la regla. Conserva el respaldo y revisa la instalación.",
        ),
    )?;
    journal(plan, ini, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reenable_out_of_order_keeps_both_team_detections_armed() {
        let hook =
            "if $enabled == 1\r\n    handling = skip\r\n    run = CommandListE01Draw\r\nendif\r\n";
        let base = format!(
            "[TextureOverrideTeamA]\r\n{hook}[TextureOverrideTeamB]\r\n{hook}[CommandListE01Draw]\r\n$coast = 1\r\n[Present]\r\n$previous = $found\r\n"
        );
        let (folder, ini) = route("E01").unwrap();
        let mut off = Disabled::new();
        for id in ["DBB", "E01", "SYN"] {
            off.insert(id.into());
        }
        let all = String::from_utf8(build(base.as_bytes(), folder, ini, &off).unwrap()).unwrap();
        assert_eq!(all.matches("$coast = 1").count(), 3);
        assert_eq!(
            all.matches(
                "if $previous == 2 || ($previous != 2 && $previous != 3) || $previous == 3"
            )
            .count(),
            2
        );
        off.remove("E01");
        let partial =
            String::from_utf8(build(base.as_bytes(), folder, ini, &off).unwrap()).unwrap();
        assert_eq!(
            partial
                .matches("if $previous == 2 || $previous == 3")
                .count(),
            2
        );
        assert!(partial.ends_with(
            "[CommandListE01Draw]\r\n$coast = 1\r\n[Present]\r\n$previous = $found\r\n"
        ));
        off.remove("DBB");
        off.remove("SYN");
        assert_eq!(
            build(base.as_bytes(), folder, ini, &off).unwrap(),
            base.as_bytes()
        );
    }

    #[test]
    fn shared_bag_and_guide_rules_reject_edits_and_keep_other_state() {
        let block = "if $bag == 1 && $guide == 0\n    handling = skip\n    ps-t100 = ResourceWideINV\n    run = CustomShader\\AzazelFocus16\\Adaptive\nelse if $guide == 1\n    handling = skip\n    ps-t100 = ResourceFocusGuide\n    run = CustomShader\\AzazelFocus16\\Adaptive\nendif\n";
        let base = format!("[TextureOverrideINV0]\n{block}[TextureOverrideINV1]\n{block}");
        let off = Disabled::from(["GB".into(), "INV".into()]);
        let both = build(base.as_bytes(), ATLAS, "Atlas.ini", &off).unwrap();
        let temp = tempfile::tempdir().unwrap();
        let mods = temp.path().join("Mods");
        let reference = temp.path().join("integration");
        let history = temp.path().join("backup");
        let run = reference.join("history").join("20261218-000000");
        fs::create_dir_all(&run).unwrap();
        fs::create_dir_all(mods.join(ATLAS)).unwrap();
        fs::create_dir_all(&history).unwrap();
        fs::write(run.join("applied"), []).unwrap();
        let digest = hash(base.as_bytes());
        let key = Path::new(ATLAS).join("Atlas.ini");
        let manifest = serde_json::json!({(key.display().to_string()):{"after":digest}});
        fs::write(run.join("manifest.json"), manifest.to_string()).unwrap();
        fs::write(history.join(format!("{digest}.ini.bak")), base.as_bytes()).unwrap();
        let path = mods.join(key);
        fs::write(&path, &both).unwrap();
        let (original, mut active) =
            canonical(&mods, &reference, &history, ATLAS, "Atlas.ini").unwrap();
        assert_eq!(active, off);
        active.remove("GB");
        let partial =
            String::from_utf8(build(&original, ATLAS, "Atlas.ini", &active).unwrap()).unwrap();
        assert_eq!(partial.matches("if 0 == 1").count(), 2);
        assert_eq!(
            partial
                .matches(
                    "else if $guide == 1\n    handling = skip\n    ps-t100 = ResourceFocusGuide"
                )
                .count(),
            2
        );
        fs::write(&path, [both.as_slice(), b"; external edit\n"].concat()).unwrap();
        assert!(canonical(&mods, &reference, &history, ATLAS, "Atlas.ini").is_err());
        assert!(build(block.as_bytes(), ATLAS, "Atlas.ini", &active).is_err());
    }

    #[test]
    fn playlist_cannot_be_disabled_even_if_an_id_is_injected() {
        for (id, _) in SCENES.into_iter().filter(|(id, _)| id.starts_with('H')) {
            assert!(!can_switch(id));
            assert!(
                build(
                    b"[Present]\n",
                    "WuWaUI-H02-Fondos",
                    "Playlist.ini",
                    &Disabled::from([id.into()])
                )
                .is_err()
            );
        }
    }
}
